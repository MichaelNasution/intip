using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;

namespace NotchFlow.Services;

public static class Win32Helper
{
    public const int WM_CLIPBOARDUPDATE = 0x031D;
    public const int WM_HOTKEY = 0x0312;
    public const int GWL_EXSTYLE = -20;
    public const int WS_EX_TOOLWINDOW = 0x00000080;
    public const int WS_EX_NOACTIVATE = 0x08000000;

    public const uint MOD_ALT = 0x0001;
    public const uint MOD_CONTROL = 0x0002;
    public const uint VK_SPACE = 0x20;
    public const uint VK_T = 0x54;
    public const int VK_CAPITAL = 0x14;

    public const int HOTKEY_ASK_TOOLS = 9001;
    public const int HOTKEY_SMART_OCR = 9002;

    public static readonly IntPtr HWND_BOTTOM = new(1);
    public static readonly IntPtr HWND_TOPMOST = new(-1);
    public const uint SWP_NOSIZE = 0x0001;
    public const uint SWP_NOMOVE = 0x0002;
    public const uint SWP_NOACTIVATE = 0x0010;

    private const byte VK_MEDIA_NEXT_TRACK = 0xB0;
    private const byte VK_MEDIA_PREV_TRACK = 0xB1;
    private const byte VK_MEDIA_PLAY_PAUSE = 0xB3;
    private const uint KEYEVENTF_EXTENDEDKEY = 0x0001;
    private const uint KEYEVENTF_KEYUP = 0x0002;

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool AddClipboardFormatListener(IntPtr hwnd);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool RemoveClipboardFormatListener(IntPtr hwnd);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool RegisterHotKey(IntPtr hWnd, int id, uint fsModifiers, uint vk);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool UnregisterHotKey(IntPtr hWnd, int id);

    [DllImport("user32.dll")]
    private static extern short GetKeyState(int nVirtKey);

    [DllImport("kernel32.dll")]
    private static extern bool GetSystemPowerStatus(out SYSTEM_POWER_STATUS lpSystemPowerStatus);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern int GetWindowLong(IntPtr hWnd, int nIndex);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern int SetWindowLong(IntPtr hWnd, int nIndex, int dwNewLong);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);

    [DllImport("user32.dll")]
    private static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    private static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);

    [DllImport("user32.dll")]
    private static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);

    [DllImport("user32.dll")]
    private static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint dwFlags);

    [DllImport("user32.dll", CharSet = CharSet.Auto)]
    private static extern bool GetMonitorInfo(IntPtr hMonitor, ref MONITORINFO lpmi);

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT
    {
        public int Left, Top, Right, Bottom;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Auto)]
    private struct MONITORINFO
    {
        public int cbSize;
        public RECT rcMonitor;
        public RECT rcWork;
        public uint dwFlags;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct SYSTEM_POWER_STATUS
    {
        public byte ACLineStatus;
        public byte BatteryFlag;
        public byte BatteryLifePercent;
        public byte SystemStatusFlag;
        public int BatteryLifeTime;
        public int BatteryFullLifeTime;
    }

    public static bool IsCapsLockOn() => (GetKeyState(VK_CAPITAL) & 0x0001) != 0;

    public static (int Percent, bool Charging, bool HasBattery) GetBatteryStatus()
    {
        try
        {
            if (GetSystemPowerStatus(out var s))
            {
                bool hasBattery = (s.BatteryFlag & 128) == 0 && s.BatteryLifePercent <= 100;
                bool charging = s.ACLineStatus == 1;
                int pct = s.BatteryLifePercent <= 100 ? s.BatteryLifePercent : 100;
                return (pct, charging, hasBattery);
            }
        }
        catch { }
        return (100, true, false);
    }

    public static void SendMediaPlayPause() => SendVirtualKey(VK_MEDIA_PLAY_PAUSE);
    public static void SendMediaNext() => SendVirtualKey(VK_MEDIA_NEXT_TRACK);
    public static void SendMediaPrev() => SendVirtualKey(VK_MEDIA_PREV_TRACK);

    private static void SendVirtualKey(byte vk)
    {
        keybd_event(vk, 0, KEYEVENTF_EXTENDEDKEY, UIntPtr.Zero);
        keybd_event(vk, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, UIntPtr.Zero);
    }

    public static void ApplyToolWindowStyle(IntPtr hwnd, bool noActivate)
    {
        int exStyle = GetWindowLong(hwnd, GWL_EXSTYLE);
        exStyle |= WS_EX_TOOLWINDOW;
        if (noActivate) exStyle |= WS_EX_NOACTIVATE;
        SetWindowLong(hwnd, GWL_EXSTYLE, exStyle);
    }

    public static void SendToBottomWithoutFocus(IntPtr hwnd)
    {
        SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }

    public static bool IsForegroundAppFullscreen(IntPtr selfHwnd)
    {
        try
        {
            var fg = GetForegroundWindow();
            if (fg == IntPtr.Zero || fg == selfHwnd) return false;

            var sb = new StringBuilder(128);
            GetClassName(fg, sb, sb.Capacity);
            var cls = sb.ToString();
            if (cls is "Progman" or "WorkerW" or "Shell_TrayWnd" or "Shell_SecondaryTrayWnd")
                return false;

            if (!GetWindowRect(fg, out var winRect)) return false;

            var mon = MonitorFromWindow(fg, 2);
            var mi = new MONITORINFO { cbSize = Marshal.SizeOf<MONITORINFO>() };
            if (!GetMonitorInfo(mon, ref mi)) return false;

            var monW = mi.rcMonitor.Right - mi.rcMonitor.Left;
            var monH = mi.rcMonitor.Bottom - mi.rcMonitor.Top;
            var winW = winRect.Right - winRect.Left;
            var winH = winRect.Bottom - winRect.Top;

            return winW >= monW && winH >= monH &&
                   winRect.Left <= mi.rcMonitor.Left + 2 &&
                   winRect.Top <= mi.rcMonitor.Top + 2;
        }
        catch
        {
            return false;
        }
    }

    public static (string Title, string Artist, string Source, bool Found) DetectActiveMediaSession()
    {
        try
        {
            var procs = Process.GetProcesses();
            foreach (var p in procs)
            {
                string title;
                string name;
                try
                {
                    title = p.MainWindowTitle;
                    name = p.ProcessName.ToLowerInvariant();
                }
                catch
                {
                    continue;
                }

                if (string.IsNullOrWhiteSpace(title)) continue;

                if (name == "spotify" && title.Contains(" - ") &&
                    !title.Equals("Spotify Free", StringComparison.OrdinalIgnoreCase) &&
                    !title.Equals("Spotify Premium", StringComparison.OrdinalIgnoreCase))
                {
                    var parts = title.Split(" - ", 2);
                    return (parts[1].Trim(), parts[0].Trim(), "Spotify", true);
                }

                if (name == "vlc" && title.EndsWith(" - VLC media player", StringComparison.OrdinalIgnoreCase))
                {
                    var clean = title[..^" - VLC media player".Length].Trim();
                    return (clean, "VLC Media Player", "VLC", true);
                }

                if (name is "chrome" or "msedge" or "firefox" or "brave" or "opera" or "vivaldi")
                {
                    if (title.Contains(" - YouTube Music", StringComparison.OrdinalIgnoreCase))
                    {
                        var clean = title.Split(" - YouTube Music", StringSplitOptions.RemoveEmptyEntries)[0].Trim();
                        return SplitArtistTrack(clean, "YouTube Music");
                    }
                    if (title.Contains(" - YouTube", StringComparison.OrdinalIgnoreCase))
                    {
                        var clean = title.Split(" - YouTube", StringSplitOptions.RemoveEmptyEntries)[0].Trim();
                        return SplitArtistTrack(clean, "YouTube");
                    }
                    if (title.Contains("• Spotify", StringComparison.OrdinalIgnoreCase) || title.Contains(" - Spotify", StringComparison.OrdinalIgnoreCase))
                    {
                        var clean = title.Split('•', StringSplitOptions.RemoveEmptyEntries)[0].Trim();
                        return SplitArtistTrack(clean, "Spotify Web");
                    }
                }
            }
        }
        catch
        {
            // Ignore process enumeration issues
        }

        return ("Midnight Lo-Fi", "Ambient Studio", "Ready", false);
    }

    private static (string Title, string Artist, string Source, bool Found) SplitArtistTrack(string raw, string source)
    {
        if (raw.Contains(" - "))
        {
            var parts = raw.Split(" - ", 2);
            return (parts[1].Trim(), parts[0].Trim(), source, true);
        }
        return (raw, source, source, true);
    }
}

public static class SystemAudioHelper
{
    private enum EDataFlow { eRender = 0, eCapture = 1, eAll = 2 }
    private enum ERole { eConsole = 0, eMultimedia = 1, eCommunications = 2 }

    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
    private class MMDeviceEnumeratorComObject { }

    [Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDeviceEnumerator
    {
        int NotImpl1();
        [PreserveSig]
        int GetDefaultAudioEndpoint(EDataFlow dataFlow, ERole role, out IMMDevice ppDevice);
    }

    [Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDevice
    {
        [PreserveSig]
        int Activate(ref Guid iid, int dwClsCtx, IntPtr pActivationParams, [MarshalAs(UnmanagedType.IUnknown)] out object ppInterface);
    }

    [Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IAudioEndpointVolume
    {
        int RegisterControlChangeNotify(IntPtr pNotify);
        int UnregisterControlChangeNotify(IntPtr pNotify);
        int GetChannelCount(out int pnChannelCount);
        int SetMasterVolumeLevel(float fLevelDB, Guid pguidEventContext);
        int SetMasterVolumeLevelScalar(float fLevel, Guid pguidEventContext);
        int GetMasterVolumeLevel(out float pfLevelDB);
        int GetMasterVolumeLevelScalar(out float pfLevel);
        int SetChannelVolumeLevel(uint nChannel, float fLevelDB, Guid pguidEventContext);
        int SetChannelVolumeLevelScalar(uint nChannel, float fLevel, Guid pguidEventContext);
        int GetChannelVolumeLevel(uint nChannel, out float pfLevelDB);
        int GetChannelVolumeLevelScalar(uint nChannel, out float pfLevel);
        int SetMute([MarshalAs(UnmanagedType.Bool)] bool bMute, Guid pguidEventContext);
        int GetMute(out bool pbMute);
    }

    private static IAudioEndpointVolume? GetEndpointVolume()
    {
        try
        {
            var enumerator = (IMMDeviceEnumerator)new MMDeviceEnumeratorComObject();
            if (enumerator.GetDefaultAudioEndpoint(EDataFlow.eRender, ERole.eMultimedia, out var device) != 0 || device == null)
                return null;
            var iid = typeof(IAudioEndpointVolume).GUID;
            if (device.Activate(ref iid, 23, IntPtr.Zero, out var obj) != 0)
                return null;
            return obj as IAudioEndpointVolume;
        }
        catch
        {
            return null;
        }
    }

    public static (int Percent, bool Muted) GetMasterVolume()
    {
        try
        {
            var vol = GetEndpointVolume();
            if (vol == null) return (65, false);
            vol.GetMasterVolumeLevelScalar(out var level);
            vol.GetMute(out var muted);
            return ((int)Math.Round(level * 100), muted);
        }
        catch
        {
            return (65, false);
        }
    }

    public static void SetMasterVolume(int percent)
    {
        try
        {
            var vol = GetEndpointVolume();
            if (vol == null) return;
            float scalar = Math.Clamp(percent / 100f, 0f, 1f);
            vol.SetMasterVolumeLevelScalar(scalar, Guid.Empty);
        }
        catch { }
    }

    public static void ToggleMute()
    {
        try
        {
            var vol = GetEndpointVolume();
            if (vol == null) return;
            vol.GetMute(out var muted);
            vol.SetMute(!muted, Guid.Empty);
        }
        catch { }
    }
}
