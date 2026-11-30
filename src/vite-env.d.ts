/// <reference types="vite/client" />
/// <reference types="svelte" />

// Injected by the Android WebView shell (see MainActivity.kt AndroidMediaBridge) for audio permission, folder picking, and media metadata.
interface AndroidMediaBridge {
  hasAudioPermission(): boolean;
  requestAudioPermission(): void;
  openAppSettings(): void;
  pickAudioFolder(): void;
  queryLocalAudioFiles(): string;
  queryLocalAudioFilesInFolder(folderPath: string): string;
  requestIgnoreBatteryOptimization(): void;
  openBrowser(url: string): void;
  openYouTubeLogin(): void;
  getYouTubeCookies(): string;
  updateMetadata(title: string, artist: string, album: string, durationSecs: number, isPlaying: boolean, artworkUrl: string | null): void;
  updatePlaybackState(isPlaying: boolean, positionSecs: number): void;
  getAvailableStorageDirs(): string;
  getSafeAreaInsets?(): string;
  openFolderInFileManager(path: string): void;
}

interface Window {
  AndroidMediaBridge?: AndroidMediaBridge;
  __onAndroidAudioPermissionResult?: (granted: boolean) => void;
  __onAndroidFolderPicked?: (path: string | null) => void;
  __handleMediaKey?: (action: string, arg?: number) => void;
  __onAndroidBackPressed?: () => void;
}
