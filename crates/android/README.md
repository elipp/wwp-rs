# Android

`libwwp.so` and the Gradle project of the app that loads it (a GameActivity). From `ctr-rs`.

Once: a JDK 17 (`JAVA_HOME`), the SDK (`ANDROID_HOME`, licences accepted: `sdkmanager --licenses`), the NDK, and

```sh
rustup target add aarch64-linux-android
cargo install cargo-ndk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/<version>
```

Then, in this folder:

```sh
cargo ndk -t arm64-v8a -P 26 build -p wwp-android --release
mkdir -p app/src/main/jniLibs/arm64-v8a
cp ../../target/aarch64-linux-android/release/libwwp.so app/src/main/jniLibs/arm64-v8a/
./gradlew installDebug
adb shell am start -n elipp.wwp_rs/.MainActivity
adb logcat -s RustStdoutStderr wwp bevy
```

The game's files: a stub, `game()` in `client/src/paths.rs`.

`androidx.games:games-activity` must be the version that the `android-activity` crate's C glue is of (its README).
