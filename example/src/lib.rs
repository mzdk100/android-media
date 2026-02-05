#![cfg(target_os = "android")]

use {
    anyhow::Result,
    jni::{
        JNIEnv, JavaVM,
        objects::{GlobalRef, JObject},
        sys::{JNI_VERSION_1_6, jint},
    },
    std::{
        ffi::c_void,
        sync::{LazyLock, OnceLock},
    },
    tokio::runtime::{Builder, Runtime},
    tracing::{Level, error},
    tracing_logcat::{LogcatMakeWriter, LogcatTag},
    tracing_subscriber::{fmt, fmt::format::Format},
};

static JAVA_VM: OnceLock<JavaVM> = OnceLock::new();
static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap()
});

fn init_logcat() {
    let tag = LogcatTag::Fixed(env!("CARGO_APK2_PACKAGE").to_owned());
    let writer = LogcatMakeWriter::new(tag).expect("Failed to initialize logcat writer");
    fmt()
        .event_format(Format::default().with_level(false).without_time())
        .with_writer(writer)
        .with_ansi(false)
        .with_max_level(Level::INFO)
        .init();
}

#[allow(non_snake_case)]
#[unsafe(no_mangle)]
extern "system" fn JNI_OnLoad(vm: JavaVM, _reserved: *mut c_void) -> jint {
    init_logcat();

    let _ = JAVA_VM.set(vm);
    RUNTIME.spawn(async {
        if let Some(vm) = JAVA_VM.get() {
            vm.attach_current_thread_permanently().unwrap();
        }
    });

    // 返回支持的 JNI 版本
    JNI_VERSION_1_6
}

#[allow(non_snake_case)]
#[unsafe(no_mangle)]
extern "C" fn Java_rust_android_MainActivity_run(env: JNIEnv, this: JObject) {
    let ctx = env.new_global_ref(this).unwrap();
    RUNTIME.spawn(async move {
        if let Some(vm) = JAVA_VM.get() {
            if let Err(e) = run(vm, ctx).await {
                error!(?e, "Run failed.");
            }
        }
    });
}

async fn run(vm: &JavaVM, context: GlobalRef) -> Result<()> {
    use android_media::*;

    let mic = AudioMicrophone::new(
        vm.get_env()?,
        &context,
        SampleRate::Rate16000.value(),
        ChannelInConfig::Mono.value(),
        AudioEncoding::Pcm16bit.value(),
    )?;
    mic.start()?;
    let data = mic.read(3000).await?;
    let player = AudioPlayer::new(
        vm.get_env()?,
        &context,
        SampleRate::Rate16000.value(),
        ChannelOutConfig::Mono.value(),
        AudioEncoding::Pcm16bit.value(),
        PlayerMode::Stream.value(),
    )?;
    player.play()?;
    player.write(&data).await?;

    Ok(())
}
