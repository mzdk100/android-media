package rust.android;

import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;
import android.os.Handler;
import android.os.HandlerThread;

/**
 * 音频播放管理类，提供音频播放功能
 */
public class Player {
    private AudioTrack audioTrack;
    private HandlerThread handlerThread;
    private Handler handler;
    private boolean isInitialized;
    private boolean isPlaying;

    private int sampleRate;
    private int channelConfig;
    private int audioFormat;
    private int bufferSize;
    private int mode;

    public Player() {
        this(16000, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT, AudioTrack.MODE_STREAM);
    }

    public Player(int sampleRate, int channelConfig, int audioFormat, int mode) {
        this.sampleRate = sampleRate;
        this.channelConfig = channelConfig;
        this.audioFormat = audioFormat;
        this.mode = mode;
        this.bufferSize = AudioTrack.getMinBufferSize(sampleRate, channelConfig, audioFormat);
    }

    public void init(int sampleRate, int channelConfig, int audioFormat, int mode) {
        if (isInitialized) {
            release();
        }

        this.sampleRate = sampleRate;
        this.channelConfig = channelConfig;
        this.audioFormat = audioFormat;
        this.mode = mode;
        this.bufferSize = AudioTrack.getMinBufferSize(sampleRate, channelConfig, audioFormat);

        audioTrack = new AudioTrack(
            AudioManager.STREAM_MUSIC,
            sampleRate,
            channelConfig,
            audioFormat,
            bufferSize,
            mode
        );
        isInitialized = true;
    }

    public void play() {
        if (!isInitialized || audioTrack == null) {
            throw new IllegalStateException("AudioTrack 未初始化");
        }
        if (isPlaying) {
            return;
        }
        audioTrack.play();
        isPlaying = true;
    }

    public void stop() {
        if (audioTrack != null && isPlaying) {
            audioTrack.stop();
            audioTrack.flush();
            isPlaying = false;
            
            // 移除所有待处理的写入任务
            if (handler != null) {
                handler.removeCallbacksAndMessages(null);
            }
        }
    }

    public void pause() {
        if (audioTrack != null && isPlaying) {
            audioTrack.pause();
            isPlaying = false;
        }
    }

    public void flush() {
        if (audioTrack != null) {
            audioTrack.flush();
        }
    }

    public void release() {
        stop();

        if (handlerThread != null) {
            handlerThread.quitSafely();
            handlerThread = null;
            handler = null;
        }

        if (audioTrack != null) {
            audioTrack.release();
            audioTrack = null;
        }

        isInitialized = false;
        isPlaying = false;
    }

    public void performWrite(short taskId, byte[] audioData) {
        if (!isPlaying || audioTrack == null) {
            onWriteFailure(taskId, "未开始播放");
            return;
        }

        if (handlerThread == null || !handlerThread.isAlive()) {
            handlerThread = new HandlerThread("PlayerWriteThread");
            handlerThread.start();
            handler = new Handler(handlerThread.getLooper());
        }

        handler.post(() -> {
            try {
                int bytesWritten = audioTrack.write(audioData, 0, audioData.length);
                if (bytesWritten < 0) {
                    onWriteFailure(taskId, "写入失败，错误码: " + bytesWritten);
                } else {
                    onWriteSuccess(taskId);
                }
            } catch (Exception e) {
                String errorMessage = e.getMessage();
                if (errorMessage == null) {
                    errorMessage = "未知错误";
                }
                onWriteFailure(taskId, errorMessage);
            }
        });
    }

    private native void onWriteSuccess(short taskId);
    private native void onWriteFailure(short taskId, String errorMessage);

    public boolean isPlaying() {
        return isPlaying;
    }

    public boolean isInitialized() {
        return isInitialized;
    }

    public int getSampleRate() {
        return sampleRate;
    }

    public int getChannelCount() {
        return (channelConfig == AudioFormat.CHANNEL_OUT_STEREO) ? 2 : 1;
    }

    public int getAudioFormat() {
        return audioFormat;
    }

    public int getBufferSize() {
        return bufferSize;
    }

    public int getMode() {
        return mode;
    }
}
