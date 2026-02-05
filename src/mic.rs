use {
    super::{constants::*, load_class},
    jni::{
        JNIEnv,
        errors::Error as JniError,
        objects::{GlobalRef, JByteArray, JObject, JString},
    },
    std::{
        collections::HashMap,
        error::Error,
        fmt::{Display, Formatter, Result as FmtResult},
        mem::transmute,
        sync::{
            LazyLock, Mutex, PoisonError,
            atomic::{AtomicI16, Ordering},
        },
    },
    tokio::sync::oneshot::{Sender, channel, error::RecvError},
    tracing::error,
};

#[derive(Debug)]
pub enum MicError {
    Jni(JniError),
    Poison(String),
    Recv(RecvError),
    Read(String),
}

impl Display for MicError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        write!(f, "MicError: ")?;
        match self {
            Self::Jni(e) => Display::fmt(e, f),
            Self::Poison(msg) => write!(f, "PoisonError: {}", msg),
            Self::Recv(e) => Display::fmt(e, f),
            Self::Read(msg) => write!(f, "ReadError: {}", msg),
        }
    }
}

impl Error for MicError {}

impl From<JniError> for MicError {
    fn from(value: JniError) -> Self {
        Self::Jni(value)
    }
}

impl From<RecvError> for MicError {
    fn from(value: RecvError) -> Self {
        Self::Recv(value)
    }
}

impl<T> From<PoisonError<T>> for MicError {
    fn from(value: PoisonError<T>) -> Self {
        Self::Poison(value.to_string())
    }
}

type MicResult<T> = Result<T, MicError>;

/// Microphone read task callbacks
static MIC_READ_CALLBACKS: LazyLock<Mutex<HashMap<i16, Sender<MicResult<Vec<u8>>>>>> =
    LazyLock::new(|| Mutex::new(Default::default()));

/// Rust wrapper for Android microphone service
pub struct AudioMicrophone {
    /// JNI environment
    env: JNIEnv<'static>,
    /// Java object instance
    this: GlobalRef,
    /// Sample rate (Hz)
    sample_rate: i32,
    /// Audio channel count
    channel_count: i32,
    /// Audio encoding format
    audio_format: i32,
}

//noinspection SpellCheckingInspection
impl AudioMicrophone {
    /// Create a new AudioMicrophone instance
    ///
    /// # Arguments
    /// * `env` - JNI environment
    /// * `context` - GlobalRef to context object (used to get the correct ClassLoader)
    /// * `sample_rate` - Sample rate (e.g., 16000, 44100, 48000)
    /// * `channel_config` - Channel configuration (use ChannelInConfig constants)
    /// * `audio_format` - Audio encoding format (use AudioEncoding constants)
    ///
    /// # Returns
    /// Returns initialized AudioMicrophone instance
    ///
    /// # Examples
    /// ```no_run
    /// let mic = AudioMicrophone::new(
    ///     env,
    ///     &context,
    ///     SampleRate::Rate16000.value(),
    ///     ChannelInConfig::Mono.value(),
    ///     AudioEncoding::Pcm16bit.value()
    /// )?;
    /// ```
    pub fn new(
        mut env: JNIEnv,
        context: &GlobalRef,
        sample_rate: i32,
        channel_config: i32,
        audio_format: i32,
    ) -> MicResult<Self> {
        // Load Mic class using ClassLoader
        let mic_class = load_class(&mut env, context, "rust.android.Mic")?;

        // Create Mic Java object
        let mic_obj = env.new_object(
            &mic_class,
            "(III)V",
            &[
                sample_rate.into(),
                channel_config.into(),
                audio_format.into(),
            ],
        )?;
        let this = env.new_global_ref(mic_obj)?;

        // Initialize audio recorder
        env.call_method(
            &this,
            "init",
            "(IIII)V",
            &[
                AudioSource::Mic.value().into(),
                sample_rate.into(),
                channel_config.into(),
                audio_format.into(),
            ],
        )?;

        unsafe {
            Ok(Self {
                env: transmute(env),
                this,
                sample_rate,
                channel_count: if channel_config == ChannelInConfig::Mono.value() {
                    1
                } else {
                    2
                },
                audio_format,
            })
        }
    }

    fn get_env(&self) -> JNIEnv<'_> {
        unsafe { self.env.unsafe_clone() }
    }

    /// Start recording
    pub fn start(&self) -> MicResult<()> {
        self.get_env()
            .call_method(&self.this, "startRecording", "()V", &[])?;

        Ok(())
    }

    /// Stop recording
    pub fn stop(&self) -> MicResult<()> {
        self.get_env().call_method(&self.this, "stop", "()V", &[])?;
        Ok(())
    }

    /// Release resources
    pub fn release(&self) -> MicResult<()> {
        self.get_env()
            .call_method(&self.this, "release", "()V", &[])?;

        Ok(())
    }

    /// Read audio data asynchronously
    ///
    /// # Arguments
    /// * `duration_ms` - Duration of audio to read in milliseconds
    ///
    /// # Returns
    /// * `Result<Vec<u8>, MicError>` - Audio data (raw PCM data)
    ///
    /// # Buffer Design
    /// To prevent stuttering, the internal buffer size is automatically calculated as 2x the requested duration.
    /// For example, if you want to read 1 second (1000ms) of data, the internal buffer will prepare at least 2 seconds of data.
    ///
    /// # Examples
    /// ```no_run
    /// let audio_data = mic.read(1000).await?; // Read 1 second of audio data
    /// ```
    pub async fn read(&self, duration_ms: i32) -> MicResult<Vec<u8>> {
        static ID: AtomicI16 = AtomicI16::new(0);
        let task_id = ID.fetch_add(1, Ordering::AcqRel);
        let (tx, rx) = channel();

        {
            let mut lock = MIC_READ_CALLBACKS.lock()?;
            lock.insert(task_id, tx);
        }

        // Calculate number of bytes to read
        // Formula: duration_ms / 1000 * sample_rate * channel_count * bytes_per_sample
        let audio_encoding = match self.audio_format {
            x if x == AudioEncoding::Pcm8bit.value() => AudioEncoding::Pcm8bit,
            x if x == AudioEncoding::Pcm16bit.value() => AudioEncoding::Pcm16bit,
            x if x == AudioEncoding::PcmFloat.value() => AudioEncoding::PcmFloat,
            _ => AudioEncoding::Pcm16bit,
        };
        let bytes_per_sample = audio_encoding.bytes_per_sample();
        let samples_per_channel = (duration_ms * self.sample_rate) / 1000;
        let total_samples = samples_per_channel * self.channel_count;
        let requested_bytes = total_samples * bytes_per_sample;

        // Buffer design: use 2x requested duration as buffer size to prevent stuttering
        let buffer_multiplier = 2;
        let buffer_bytes = requested_bytes * buffer_multiplier;

        // Call Java layer's read method
        self.get_env()
            .call_method(
                &self.this,
                "performRead",
                "(SII)V",
                &[task_id.into(), requested_bytes.into(), buffer_bytes.into()],
            )?
            .v()?;

        rx.await?
    }

    /// Get sample rate
    pub fn get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    /// Get channel count
    pub fn get_channel_count(&self) -> i32 {
        self.channel_count
    }

    /// Get audio format
    pub fn get_audio_format(&self) -> i32 {
        self.audio_format
    }

    /// Get buffer size
    pub fn get_buffer_size(&self) -> MicResult<i32> {
        Ok(self
            .get_env()
            .call_method(&self.this, "getBufferSize", "()I", &[])?
            .i()?)
    }

    /// Calculate number of bytes for a specified duration
    pub fn calculate_bytes_for_duration(&self, duration_ms: i32) -> i32 {
        let audio_encoding = match self.audio_format {
            x if x == AudioEncoding::Pcm8bit.value() => AudioEncoding::Pcm8bit,
            x if x == AudioEncoding::Pcm16bit.value() => AudioEncoding::Pcm16bit,
            x if x == AudioEncoding::PcmFloat.value() => AudioEncoding::PcmFloat,
            _ => AudioEncoding::Pcm16bit,
        };
        let bytes_per_sample = audio_encoding.bytes_per_sample();
        let samples_per_channel = (duration_ms * self.sample_rate) / 1000;
        samples_per_channel * self.channel_count * bytes_per_sample
    }
}

unsafe impl Send for AudioMicrophone {}
unsafe impl Sync for AudioMicrophone {}

impl Drop for AudioMicrophone {
    fn drop(&mut self) {
        if let Err(e) = self.release() {
            error!(?e, "Dropping error.");
        }
    }
}

//noinspection SpellCheckingInspection
/// Microphone read success callback
///
/// This function is called by the Java layer after audio data is successfully read
///
/// # Arguments
/// * `env` - JNI environment
/// * `_this` - Java object
/// * `task_id` - Task ID
/// * `audio_data` - Audio data byte array
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
extern "C" fn Java_rust_android_Mic_onReadSuccess(
    env: JNIEnv,
    _this: JObject,
    task_id: i16,
    audio_data: JByteArray,
) {
    let Ok(mut lock) = MIC_READ_CALLBACKS.lock() else {
        return;
    };
    let Some(tx) = lock.remove(&task_id) else {
        return;
    };
    drop(lock);

    if audio_data.is_null() {
        let _ = tx.send(Err(MicError::Read("Read succeeded but audio data is empty".into())));
        return;
    }

    let mut buf = vec![0; env.get_array_length(&audio_data).unwrap_or(0) as _];
    let _ = match env.get_byte_array_region(&audio_data, 0, &mut buf) {
        Ok(()) => tx.send(Ok(buf.into_iter().map(|i| i as _).collect::<Vec<_>>())),
        Err(e) => tx.send(Err(e.into())),
    };
}

//noinspection SpellCheckingInspection
/// Microphone read failure callback
///
/// This function is called by the Java layer after audio data read fails
///
/// # Arguments
/// * `env` - JNI environment
/// * `_this` - Java object
/// * `task_id` - Task ID
/// * `error_message` - Error message (string)
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
extern "C" fn Java_rust_android_Mic_onReadFailure(
    mut env: JNIEnv,
    _this: JObject,
    task_id: i16,
    error_message: JString,
) {
    let Ok(mut lock) = MIC_READ_CALLBACKS.lock() else {
        return;
    };
    let Some(tx) = lock.remove(&task_id) else {
        return;
    };

    let error_msg = match env.get_string(&error_message) {
        Ok(msg) => msg.to_string_lossy().to_string(),
        Err(e) => format!("Parsing error failed: {}", e),
    };
    if let Err(e) = tx.send(Err(MicError::Read(format!(
        "Mic read failed: {}",
        error_msg
    )))) {
        error!(?e, "Sending error failed.");
    }
}
