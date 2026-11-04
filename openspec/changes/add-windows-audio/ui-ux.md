# UI/UX: add-windows-audio

**Estado:** Aplica

**Justificación si "No aplica":** —

The interface is the same on both systems. What's visible in this change is the audio status wording on Windows, and installing the app. No component is added or restyled.

## Componentes y flujos

| Componente | Cambio | Estados |
|---|---|---|
| Transport bar, audio status (`TransportBar.svelte`) | None in markup. On Windows the buffer shown is the last callback's size, and the dropout count is the inferred one (design.md → Dropouts on Windows) | unchanged: on (buffer · rate · latency), dropouts increasing, rate mismatch |
| Audio-off banner (`role="status"`) | The message text comes from the active driver instead of being fixed to JACK wording. Windows messages are below | no output device, output can't be opened, output device went away |
| Start-up | None | — |
| Windows installer (NSIS) | New: per-user install, Start menu entry, listed in the system's app list for removal | installing, installed, removing |

Messages on Windows, in the same plain style as the Linux ones:

| Situation | Message |
|---|---|
| No output device | "Audio is off: no speakers or headphones were found. You can keep writing. Connect an output and reopen the app to hear your song." |
| Device can't be opened (in use exclusively, unsupported format) | "Audio is off: the sound output couldn't be opened (<reason>). You can keep writing. Close other apps that use sound and reopen the app." |
| Device removed while running | "Audio stopped because the sound output went away. You can keep writing. Reconnect it and reopen the app to hear your song." |

The Linux messages don't change, including the one that names `pipewire-jack`.

## Wireframes / mockups

Sin mockup. The layout doesn't change. The audio status stays at the right end of the transport bar, and the off banner stays under it:

```
[Play] [Stop] … [Undo] [Redo] [Export…]            480 · 48 kHz · 20.0 ms  3 dropouts
Audio stopped because the sound output went away. You can keep writing. …
```

## Accesibilidad

What's in place is inherited from `add-daw-core`: the banner is a polite live region (`role="status"`), the status has a descriptive `title`, and the main flows work from the keyboard. On Windows these go through WebView2 and UI Automation instead of WebKitGTK and AT-SPI, so they're checked again there.

| Aspecto | Decisión |
|---|---|
| Roles ARIA | Unchanged. The off banner keeps `role="status"`, so the new Windows messages are announced |
| Navegación por teclado | Unchanged. Checked on Windows for keys WebView2 handles differently: F-keys, Alt (which opens no menu here), Tab order |
| Foco visible | Unchanged; checked under WebView2 and in Windows high-contrast mode |
| Contraste | Unchanged, AA in both themes. Windows "contrast themes" (forced colours) are checked so the hints stay distinguishable without colour |
| Lectores de pantalla | Live-region announcements of the audio messages checked with Narrator, in place of Orca on Linux |
