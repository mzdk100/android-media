package rust.android;

import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.os.Handler;
import android.os.HandlerThread;

/**
 * 麦克风管理类，提供音频录制功能
 */
public class Mic {
    private AudioRecord audioRecord;
    private HandlerThread handlerThread;
    private Handler handler;
    private boolean isInitialized;
    private boolean isRecording;

    private int sampleRate;
    private int channelConfig;
    private int audioFormat;
    private int bufferSize;

    public Mic() {
        this(16000, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
    }

    public Mic(int sampleRate, int channelConfig, int audioFormat) {
        this.sampleRate = sampleRate;
        this.channelConfig = channelConfig;
        this.audioFormat = audioFormat;
        this.bufferSize = AudioRecord.getMinBufferSize(sampleRate, channelConfig, audioFormat);
    }

    public void init(int audioSource, int sampleRate, int channelConfig, int audioFormat) {
        if (isInitialized) {
            release();
        }

        this.sampleRate = sampleRate;
        this.channelConfig = channelConfig;
        this.audioFormat = audioFormat;
        this.bufferSize = AudioRecord.getMinBufferSize(sampleRate, channelConfig, audioFormat);

        audioRecord = new AudioRecord(audioSource, sampleRate, channelConfig, audioFormat, bufferSize);
        isInitialized = true;
    }

    public void startRecording() {
        if (!isInitialized || audioRecord == null) {
            throw new IllegalStateException("AudioRecord 未初始化");
        }
        if (isRecording) {
            return;
        }
        audioRecord.startRecording();
        isRecording = true;
    }

    public void stop() {
        if (audioRecord != null && isRecording) {
            audioRecord.stop();
            isRecording = false;
        }
    }

    public void release() {
        stop();

        if (handlerThread != null) {
            handlerThread.quitSafely();
            handlerThread = null;
            handler = null;
        }

        if (audioRecord != null) {
            audioRecord.release();
            audioRecord = null;
        }

        isInitialized = false;
        isRecording = false;
    }

    public void performRead(short taskId, int requestedBytes, int bufferBytes) {
        if (!isRecording || audioRecord == null) {
            onReadFailure(taskId, "未开始录音");
            return;
        }

        if (handlerThread == null || !handlerThread.isAlive()) {
            handlerThread = new HandlerThread("MicReadThread");
            handlerThread.start();
            handler = new Handler(handlerThread.getLooper());
        }

        handler.post(() -> {
            try {
                int actualBufferSize = Math.max(requestedBytes, audioRecord.getBufferSizeInFrames() * getChannelCount() * 4);
                byte[] internalBuffer = new byte[actualBufferSize];
                int totalRead = 0;

                while (totalRead < requestedBytes && isRecording) {
                    int bytesToRead = requestedBytes - totalRead;
                    int readSize = audioRecord.read(internalBuffer, totalRead, bytesToRead);

                    if (readSize > 0) {
                        totalRead += readSize;
                    } else if (readSize == AudioRecord.ERROR_INVALID_OPERATION) {
                        onReadFailure(taskId, "无效操作");
                        return;
                    } else if (readSize == AudioRecord.ERROR_BAD_VALUE) {
                        onReadFailure(taskId, "参数错误");
                        return;
                    } else if (readSize == AudioRecord.ERROR_DEAD_OBJECT) {
                        onReadFailure(taskId, "音频记录器已失效");
                        return;
                    } else {
                        Thread.sleep(10);
                    }
                }

                byte[] result = new byte[totalRead];
                System.arraycopy(internalBuffer, 0, result, 0, totalRead);
                onReadSuccess(taskId, result);

            } catch (Exception e) {
                String errorMessage = e.getMessage();
                if (errorMessage == null) {
                    errorMessage = "未知错误";
                }
                onReadFailure(taskId, errorMessage);
            }
        });
    }

    private native void onReadSuccess(short taskId, byte[] audioData);
    private native void onReadFailure(short taskId, String errorMessage);

    public boolean isRecording() {
        return isRecording;
    }

    public boolean isInitialized() {
        return isInitialized;
    }

    public int getSampleRate() {
        return sampleRate;
    }

    public int getChannelCount() {
        return (channelConfig == AudioFormat.CHANNEL_IN_STEREO) ? 2 : 1;
    }

    public int getAudioFormat() {
        return audioFormat;
    }

    public int getBufferSize() {
        return bufferSize;
    }

    public int calculateBytesForDuration(int durationMs) {
        int bytesPerSample;
        switch (audioFormat) {
            case AudioFormat.ENCODING_PCM_8BIT:
                bytesPerSample = 1;
                break;
            case AudioFormat.ENCODING_PCM_16BIT:
                bytesPerSample = 2;
                break;
            case AudioFormat.ENCODING_PCM_FLOAT:
                bytesPerSample = 4;
                break;
            default:
                bytesPerSample = 2;
        }
        int samplesPerChannel = (durationMs * sampleRate) / 1000;
        return samplesPerChannel * getChannelCount() * bytesPerSample;
    }

    public static int getRecommendedAudioSource() {
        return MediaRecorder.AudioSource.VOICE_RECOGNITION;
    }
}
