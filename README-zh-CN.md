# android-media

一个基于 Rust 的 Android 媒体库，提供了简洁易用的音频录制和播放功能。

中文 | **[English](README.md)**

## 特性

- 🎤 **音频录制** - 支持麦克风录音，异步读取音频数据
- 🔊 **音频播放** - 支持流式和静态两种播放模式
- 🎯 **类型安全** - 使用枚举封装常量，提供类型安全的 API
- ⚡ **异步支持** - 基于 Tokio 的异步 API，避免阻塞主线程
- 🔄 **JNI 集成** - 与 Android 原生 AudioRecord 和 AudioTrack 无缝集成
- 📦 **零依赖** - 除了必需的 JNI 和 Tokio 外无其他第三方依赖

## 快速开始

### 安装依赖

首先需要安装 `cargo-apk2`，这是一个用于构建 Android APK 的工具：

```bash
cargo install cargo-apk2
```

然后将 `android-media` 添加到你的项目中：

```bash
cargo add android-media
```

### 运行示例

```bash
cd example
cargo apk2 run
```

## 使用示例

### 音频录制

```rust
use android_media::{
    AudioMicrophone,
    AudioEncoding,
    ChannelInConfig,
    SampleRate,
};

// 创建麦克风实例
let mic = AudioMicrophone::new(
    env,
    &context,
    SampleRate::Rate16000.value(),    // 采样率 16000Hz
    ChannelInConfig::Mono.value(),      // 单声道
    AudioEncoding::Pcm16bit.value(),     // 16位PCM编码
)?;

// 开始录音
mic.start()?;

// 读取3秒的音频数据
let audio_data = mic.read(3000).await?;

// 停止录音
mic.stop()?;
```

### 音频播放

```rust
use android_media::{
    AudioPlayer,
    AudioEncoding,
    ChannelOutConfig,
    PlayerMode,
    SampleRate,
};

// 创建播放器实例
let player = AudioPlayer::new(
    env,
    &context,
    SampleRate::Rate16000.value(),    // 采样率 16000Hz
    ChannelOutConfig::Mono.value(),    // 单声道
    AudioEncoding::Pcm16bit.value(),   // 16位PCM编码
    PlayerMode::Stream.value(),       // 流式播放模式
)?;

// 开始播放
player.play()?;

// 写入音频数据
player.write(&audio_data).await?;

// 停止播放
player.stop()?;
```

### 录音并播放

```rust
async fn record_and_play(env: JNIEnv, context: GlobalRef) -> anyhow::Result<()> {
    use android_media::*;

    // 创建麦克风
    let mic = AudioMicrophone::new(
        env,
        &context,
        SampleRate::Rate16000.value(),
        ChannelInConfig::Mono.value(),
        AudioEncoding::Pcm16bit.value(),
    )?;

    // 录制3秒音频
    mic.start()?;
    let data = mic.read(3000).await?;
    mic.stop()?;

    // 播放录制的音频
    let player = AudioPlayer::new(
        env,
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
```

## API 文档

### 音频常量

#### SampleRate
音频采样率枚举，支持以下标准采样率：
- `Rate8000` - 8000 Hz，语音识别常用
- `Rate16000` - 16000 Hz，语音应用标准
- `Rate22050` - 22050 Hz
- `Rate44100` - 44100 Hz，CD音频标准
- `Rate48000` - 48000 Hz，专业音频标准

```rust
use android_media::SampleRate;

let rate = SampleRate::Rate16000;
assert_eq!(rate.value(), 16000);
```

#### AudioEncoding
音频编码格式枚举：
- `Pcm8bit` - 8位PCM编码
- `Pcm16bit` - 16位PCM编码（最常用）
- `PcmFloat` - 32位浮点PCM编码

```rust
use android_media::AudioEncoding;

let encoding = AudioEncoding::Pcm16bit;
assert_eq!(encoding.value(), 2);
assert_eq!(encoding.bytes_per_sample(), 2);
```

#### ChannelInConfig / ChannelOutConfig
音频通道配置：
- `Mono` - 单声道
- `Stereo` - 立体声

```rust
use android_media::ChannelInConfig;

let config = ChannelInConfig::Mono;
assert_eq!(config.value(), 16);
assert_eq!(config.channel_count(), 1);
```

#### AudioSource
音频源类型：
- `Default` - 默认音频源
- `Mic` - 主麦克风
- `Camcorder` - 摄像机音频
- `VoiceRecognition` - 语音识别（带噪声抑制）
- `VoiceCommunication` - 语音通话（带回声消除）

#### PlayerMode
播放器模式：
- `Static` - 静态模式，适合短音频
- `Stream` - 流式模式，适合长音频和实时流

### AudioMicrophone

麦克风录音的 Rust 包装器。

#### 方法

- `new()` - 创建新的麦克风实例
- `start()` - 开始录音
- `stop()` - 停止录音
- `read(duration_ms)` - 异步读取指定时长的音频数据
- `release()` - 释放资源
- `get_sample_rate()` - 获取采样率
- `get_channel_count()` - 获取通道数
- `get_audio_format()` - 获取音频格式
- `get_buffer_size()` - 获取缓冲区大小
- `calculate_bytes_for_duration(duration_ms)` - 计算指定时长的字节数

### AudioPlayer

音频播放器的 Rust 包装器。

#### 方法

- `new()` - 创建新的播放器实例
- `play()` - 开始播放
- `stop()` - 停止播放
- `pause()` - 暂停播放
- `flush()` - 清空缓冲区
- `release()` - 释放资源
- `write(audio_data)` - 异步写入音频数据
- `get_sample_rate()` - 获取采样率
- `get_channel_count()` - 获取通道数
- `get_audio_format()` - 获取音频格式
- `get_mode()` - 获取播放模式
- `get_buffer_size()` - 获取缓冲区大小

## 权限要求

使用音频录制功能需要在 `AndroidManifest.xml` 中添加麦克风权限：

```toml
[[package.metadata.android.uses_permission]]
name = "android.permission.RECORD_AUDIO"
```

## 平台支持

- Android API 23+ (Android 6.0 Marshmallow 及以上版本)

## 开发环境

- Rust 2024 Edition
- Android NDK
- cargo-apk2

## 许可证

Apache License 2.0

## 作者的相关项目

- [Compo](https://github.com/mzdk100/compo) - 核心声明式响应式组件框架
- [Compo Platform Loop](https://github.com/mzdk100/compo-platform-loop) - 跨平台事件循环实现
- [Compo Window](https://github.com/mzdk100/compo-window) - Compo窗口组件
- [cargo-apk2](https://github.com/mzdk100/cargo-apk2) - 使用 Cargo 构建 Android 应用程序的工具

## 贡献

欢迎提交 Issue 和 Pull Request！