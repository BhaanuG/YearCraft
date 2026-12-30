# Project-local Android SDK & JDK 21 setup strictly inside D:\My Projects\YearCraft\android
# Never installs to C: and never modifies global environment variables.
$ErrorActionPreference = "Stop"

$Root      = "D:\My Projects\YearCraft\android"
$Tools     = "$Root\.tools"
$JdkDir    = "$Tools\jdk"
$SdkDir    = "$Tools\sdk"
$CacheDir  = "$Root\.cache"
$GradleDir = "$Tools\gradle"
$EmuDir    = "$Root\.emulator"

New-Item -ItemType Directory -Force -Path $JdkDir, $SdkDir, $CacheDir, $GradleDir, $EmuDir | Out-Null

# 1. Portable Eclipse Temurin JDK 21 (only if missing)
if (-not (Get-ChildItem $JdkDir -Filter "javac.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1)) {
    Write-Host "Downloading Eclipse Temurin JDK 21 zip to $CacheDir..."
    $jdkZip = "$CacheDir\jdk21.zip"
    curl.exe -L --retry 3 --retry-delay 2 -C - -o $jdkZip "https://api.adoptium.net/v3/binary/latest/21/ga/windows/x64/jdk/hotspot/normal/eclipse"
    if ($LASTEXITCODE -ne 0) { throw "JDK 21 download failed (exit $LASTEXITCODE)" }
    Expand-Archive -Path $jdkZip -DestinationPath $JdkDir -Force
    Remove-Item $jdkZip -Force
}

$JdkHome = (Get-ChildItem $JdkDir -Filter "javac.exe" -Recurse | Select-Object -First 1).Directory.Parent.FullName
Write-Host "JDK_HOME=$JdkHome"

# 2. Portable Gradle 8.7 (only if missing)
if (-not (Get-ChildItem $GradleDir -Filter "gradle.bat" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1)) {
    Write-Host "Downloading portable Gradle 8.7 to $CacheDir..."
    $gradleZip = "$CacheDir\gradle-8.7-bin.zip"
    curl.exe -L --retry 3 --retry-delay 2 -C - -o $gradleZip "https://services.gradle.org/distributions/gradle-8.7-bin.zip"
    if ($LASTEXITCODE -ne 0) { throw "Gradle download failed (exit $LASTEXITCODE)" }
    Expand-Archive -Path $gradleZip -DestinationPath $GradleDir -Force
    Remove-Item $gradleZip -Force
}

# 3. Android Command-Line Tools (only if missing)
$SdkManager = "$SdkDir\cmdline-tools\latest\bin\sdkmanager.bat"
if (-not (Test-Path $SdkManager)) {
    Write-Host "Downloading Android Command-Line Tools to $CacheDir..."
    $cliZip = "$CacheDir\cmdline-tools.zip"
    curl.exe -L --retry 3 --retry-delay 2 -C - -o $cliZip "https://dl.google.com/android/repository/commandlinetools-win-11076708_latest.zip"
    if ($LASTEXITCODE -ne 0) { throw "Command-Line Tools download failed (exit $LASTEXITCODE)" }
    $extractTmp = "$CacheDir\cli-extract"
    if (Test-Path $extractTmp) { Remove-Item $extractTmp -Recurse -Force }
    Expand-Archive -Path $cliZip -DestinationPath $extractTmp -Force
    New-Item -ItemType Directory -Force -Path "$SdkDir\cmdline-tools" | Out-Null
    if (Test-Path "$SdkDir\cmdline-tools\latest") { Remove-Item "$SdkDir\cmdline-tools\latest" -Recurse -Force }
    Move-Item "$extractTmp\cmdline-tools" "$SdkDir\cmdline-tools\latest"
    Remove-Item $cliZip, $extractTmp -Force
}

$env:JAVA_HOME         = $JdkHome
$env:ANDROID_HOME      = $SdkDir
$env:ANDROID_SDK_ROOT  = $SdkDir
$env:ANDROID_USER_HOME = "$Root\.cache\android-user"
$env:GRADLE_USER_HOME  = "$Root\.cache\gradle"
$env:ANDROID_AVD_HOME  = $EmuDir
$env:TEMP              = "$CacheDir\tmp"
$env:TMP               = "$CacheDir\tmp"
New-Item -ItemType Directory -Force -Path $env:ANDROID_USER_HOME, $env:GRADLE_USER_HOME, $env:TEMP | Out-Null

# 3. Install platform-tools, Android 34 platform & build-tools 34.0.0
Write-Host "Accepting Android SDK licenses and installing platform-tools, platforms;android-34, build-tools;34.0.0..."
1..20 | ForEach-Object { "y" } | & $SdkManager --sdk_root="$SdkDir" --licenses | Out-Null
& $SdkManager --sdk_root="$SdkDir" "platform-tools" "platforms;android-34" "build-tools;34.0.0"

Write-Host "Project-local Android SDK ready at $SdkDir"
