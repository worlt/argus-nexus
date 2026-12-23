# Startup and tray

This page describes the **Startup and tray** section on the Settings page: starting when signing in to Windows, the default page, the shortcut to tray and components settings, and the window state remembered by the main window.

This section contains the following settings:

- **Start when signing in to Windows**: Off by default. When enabled, Argus Nexus launches with `--hidden` at sign-in and runs in the system tray; click the tray icon or press the global shortcut to open the window. When enabled from an instance opened via Task Manager replacement, Argus Nexus locates the installed executable; if it reports that none was found, launch Argus Nexus from its install location and enable the setting there.
- **Default page**: The page shown when the window first opens after Argus Nexus starts: Processes (default), Performance, Services, Startup, Connections, or History, regardless of which page was open before exiting. When Argus Nexus starts silently in the tray or is opened via Task Manager replacement, the chosen page is shown when the window first opens; when Argus Nexus restarts automatically after an in-app update, it still returns to the page that was open before the update.
- **Tray and components**: **Show tray icon**, **Tray icon**, **Hover card**, right-click action on the tray icon, keeping Argus Nexus in the tray when closed, reopening from the tray, and the refresh rate in the tray live on the [Components page](../resident-mode.md#components-page); click **Open Components** to go there.

## Ultra-lightweight background mode

This mode is enabled by default. After the main window closes to the system tray, Argus Nexus exits the interface process and keeps only the background work required by enabled components. It skips detailed process sampling and uses low-power scheduling and memory reclamation. Turn it off in this section to keep the interface process resident while the window is hidden. The tray quick panel and tray menu also provide a toggle. Opening the window again starts the interface process.

## Main window state

The main window remembers its last state. A maximized window opens maximized again. A restored window keeps its previous position and size. If it was minimized, it reopens in the state it had before minimizing. A hidden tray launch keeps the window hidden until opened. If its monitor is disconnected, Windows moves it to an available display.

The main window remembers its previous state:

- Exiting or closing to the tray while maximized reopens the window maximized.
- Restoring to a normal window preserves its last position and size on the next open. Even when a secondary display uses a different scaling factor from the primary display, reopening on that same secondary display preserves the window's pixel dimensions.
- Exiting while minimized restores the pre-minimized state on the next launch.
- Launching in tray mode keeps the window hidden and restores its state when first opened.
- If the previous monitor is disconnected, Windows moves the window onto an available screen.
