using System.Diagnostics;
using System.IO;
using System.Media;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;
using System.Windows.Threading;
using Intip.Models;
using Intip.Services;
using Intip.Views;
using Forms = System.Windows.Forms;
using WpfBrushes = System.Windows.Media.Brushes;
using WpfColor = System.Windows.Media.Color;
using WpfPoint = System.Windows.Point;

namespace Intip;

public partial class MainWindow : Window
{
    private readonly string? _screenshotPath;
    private readonly bool _isScreenshotMode;
    private readonly bool _openSettingsOnLaunch;
    private int _renderedFrames;
    private bool _screenshotSaved;
    private DispatcherTimer? _screenshotFallbackTimer;

    private AppState _state = new();
    private SettingsWindow? _settingsWindow;
    private bool _isExpanded;
    private bool _isPinned;
    private bool _isHiddenByFullscreen;
    private bool _isInitializing = true;
    private bool _dotsHovered;
    private string _activePageId = "Music";
    private bool _showLyricsInline = true;
    private bool _lastCapsLockState;

    private readonly DispatcherTimer _clockTimer = new();
    private readonly DispatcherTimer _animTimer = new();
    private readonly DispatcherTimer _springTimer = new();
    private readonly DispatcherTimer _mediaPollTimer = new();
    private readonly DispatcherTimer _collapseDelayTimer = new();
    private readonly DispatcherTimer _hudDismissTimer = new();

    // Exact damped spring physics extracted from nusa.exe (0x14005dcc8 & 0x140096014..0x1400960c0)
    private double _springW = 160.0, _springWVel;
    private double _springH = 34.0, _springHVel;
    private double _targetW = 160.0, _targetH = 34.0;
    private DateTime _lastSpringTick = DateTime.UtcNow;

    // Exact geometry constants from 0x14008c070 & 0x14009a07a
    private const double MinimalPillWidth = 150.0;
    private const double MinimalPillHeight = 30.0;
    private const double ClosedPillWidth = 160.0;
    private const double ActivePillWidth = 256.0;
    private const double ClosedPillHeight = 34.0;
    private const double ExpandedNotchWidth = 520.0;
    private const double ExpandedNotchHeightStandard = 172.0;
    private const double ExpandedNotchHeightLyrics = 202.0;
    private const double CompactCornerRadius = 14.0;
    private const double ExpandedCornerRadius = 30.0;
    private const double OpenSpringK = 260.0;
    private const double OpenSpringC = 32.2;
    private const double CloseSpringK = 520.0;
    private const double CloseSpringC = 45.6;
    private const double FastAnimMultiplier = 1.35;
    private const double SpringPosEps = 0.002;
    private const double SpringVelEps = 0.05;

    private HwndSource? _hwndSource;
    private IntPtr _hwnd;
    private Forms.NotifyIcon? _trayIcon;

    // Media & Synced Lyrics state
    private bool _isPlaying = true;
    private string _currentTitle = "Midnight Lo-Fi";
    private string _currentArtist = "Ambient Studio";
    private string _currentSource = "Ready";
    private List<LyricLine> _lyrics = [];
    private int _lyricIndex = 1;
    private int _lyricTickCounter;
    private bool _updatingVolumeSlider;

    // Pomodoro & Water reminder state
    private string _pomoMode = "Work";
    private int _pomoRemainingSec;
    private int _pomoTotalSec;
    private bool _pomoRunning;
    private DateTime _lastWaterReminder = DateTime.Now;
    private string _lastNotifiedPrayer = "";

    // Animation ticks
    private int _animTick;
    private readonly Random _rng = new();
    private WpfPoint _shelfDragStart;

    public MainWindow(string? screenshotPath = null, bool openSettingsOnLaunch = false)
    {
        InitializeComponent();
        _screenshotPath = screenshotPath;
        _isScreenshotMode = !string.IsNullOrWhiteSpace(screenshotPath);
        _openSettingsOnLaunch = openSettingsOnLaunch;

        if (_isScreenshotMode)
        {
            ShowActivated = false;
            Topmost = false;
            ShowInTaskbar = false;
        }

        _state = StateStore.Load();
        _state.Settings.EnsureValidPages();
        _activePageId = _state.Settings.EnabledPages[0];
        _showLyricsInline = _state.Settings.ShowLyrics;
        _lyrics = UtilityServices.GetDefaultDemoLyrics();
        _pomoTotalSec = _state.Settings.PomodoroWorkMin * 60;
        _pomoRemainingSec = _pomoTotalSec;
        _lastCapsLockState = Win32Helper.IsCapsLockOn();

        SourceInitialized += MainWindow_SourceInitialized;
        Loaded += MainWindow_Loaded;
        Closing += MainWindow_Closing;
    }

    private void MainWindow_SourceInitialized(object? sender, EventArgs e)
    {
        _hwnd = new WindowInteropHelper(this).Handle;
        Win32Helper.ApplyToolWindowStyle(_hwnd, _isScreenshotMode);

        if (_isScreenshotMode)
        {
            Win32Helper.SendToBottomWithoutFocus(_hwnd);
        }
        else
        {
            _hwndSource = HwndSource.FromHwnd(_hwnd);
            _hwndSource?.AddHook(WndProc);
            Win32Helper.AddClipboardFormatListener(_hwnd);
            Win32Helper.RegisterHotKey(_hwnd, Win32Helper.HOTKEY_ASK_TOOLS, Win32Helper.MOD_CONTROL | Win32Helper.MOD_ALT, Win32Helper.VK_SPACE);
            Win32Helper.RegisterHotKey(_hwnd, Win32Helper.HOTKEY_SMART_OCR, Win32Helper.MOD_CONTROL | Win32Helper.MOD_ALT, Win32Helper.VK_T);
        }
    }

    private void MainWindow_Loaded(object sender, RoutedEventArgs e)
    {
        InitVolumeAndBackgroundData();
        ApplyVisualStyle();
        RefreshAllViews();
        SwitchToPage(_activePageId);

        if (_isScreenshotMode)
        {
            // Clean subtle desktop top-edge backdrop so screenshot shows the sleek minimalist notch clearly
            RootBackdrop.Background = new LinearGradientBrush(
                WpfColor.FromRgb(20, 26, 38),
                WpfColor.FromRgb(12, 16, 25),
                90);
            _isPinned = true;
            SetExpanded(true);
            PositionWindowForScreenshot();
            Win32Helper.SendToBottomWithoutFocus(_hwnd);

            CompositionTarget.Rendering += OnScreenshotRenderingFrame;
            _screenshotFallbackTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(16) };
            _screenshotFallbackTimer.Tick += (_, _) => AdvanceScreenshotFrame();
            _screenshotFallbackTimer.Start();
        }
        else
        {
            SetupTrayIcon();
            SetExpanded(false);
            PositionNotchOnSelectedDisplay();
            if (_openSettingsOnLaunch)
                OpenSettingsWindow();
        }

        StartTimers();
        _isInitializing = false;
    }

    private void OnScreenshotRenderingFrame(object? sender, EventArgs e) => AdvanceScreenshotFrame();

    private void AdvanceScreenshotFrame()
    {
        if (_screenshotSaved) return;
        _renderedFrames++;
        AnimateFrame();

        if (_renderedFrames >= 120)
        {
            _screenshotSaved = true;
            CompositionTarget.Rendering -= OnScreenshotRenderingFrame;
            _screenshotFallbackTimer?.Stop();
            CaptureAndExitScreenshot();
        }
    }

    private void CaptureAndExitScreenshot()
    {
        try
        {
            UpdateLayout();
            var dpi = VisualTreeHelper.GetDpi(this);
            int widthPx = Math.Max(1, (int)Math.Round(ActualWidth * dpi.DpiScaleX));
            int heightPx = Math.Max(1, (int)Math.Round(ActualHeight * dpi.DpiScaleY));

            var rtb = new RenderTargetBitmap(widthPx, heightPx, dpi.PixelsPerInchX, dpi.PixelsPerInchY, PixelFormats.Pbgra32);
            rtb.Render(RootBackdrop);

            var outPath = System.IO.Path.GetFullPath(_screenshotPath!);
            var dir = System.IO.Path.GetDirectoryName(outPath);
            if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);

            var encoder = new PngBitmapEncoder();
            encoder.Frames.Add(BitmapFrame.Create(rtb));
            using var fs = File.Create(outPath);
            encoder.Save(fs);
        }
        catch { }
        finally
        {
            System.Windows.Application.Current.Shutdown(0);
        }
    }

    private void PositionWindowForScreenshot()
    {
        Width = ExpandedNotchWidth + 28; // 520 DIP notch + outer shadow margin
        Height = ExpandedNotchHeightLyrics + 28; // 202 DIP tall lyrics notch + margin
        var screen = Forms.Screen.PrimaryScreen?.WorkingArea ?? new System.Drawing.Rectangle(0, 0, 1280, 720);
        var dpi = VisualTreeHelper.GetDpi(this);
        Left = (screen.Left + (screen.Width - Width * dpi.DpiScaleX) / 2.0) / dpi.DpiScaleX;
        Top = (screen.Top + 40) / dpi.DpiScaleY;
    }

    private void MainWindow_Closing(object? sender, System.ComponentModel.CancelEventArgs e)
    {
        if (!_isScreenshotMode)
        {
            StateStore.Save(_state);
            if (_hwnd != IntPtr.Zero)
            {
                Win32Helper.RemoveClipboardFormatListener(_hwnd);
                Win32Helper.UnregisterHotKey(_hwnd, Win32Helper.HOTKEY_ASK_TOOLS);
                Win32Helper.UnregisterHotKey(_hwnd, Win32Helper.HOTKEY_SMART_OCR);
            }
            if (_trayIcon != null)
            {
                _trayIcon.Visible = false;
                _trayIcon.Dispose();
            }
            _settingsWindow?.Close();
        }
    }

    // ==================== SYSTEM TRAY ====================
    private void SetupTrayIcon()
    {
        _trayIcon = new Forms.NotifyIcon
        {
            Text = "Intip - Desktop Notch",
            Icon = System.Drawing.SystemIcons.Application,
            Visible = true
        };

        var menu = new Forms.ContextMenuStrip();
        menu.Items.Add("Open / Close Notch", null, (_, _) => Dispatcher.Invoke(() =>
        {
            _isPinned = !_isExpanded;
            SetExpanded(!_isExpanded);
        }));
        menu.Items.Add("Quick Tools (Ctrl+Alt+Space)", null, (_, _) => Dispatcher.Invoke(OpenQuickTools));
        menu.Items.Add("Smart Screen OCR (Ctrl+Alt+T)", null, (_, _) => Dispatcher.Invoke(LaunchSnipOcr));
        menu.Items.Add("Settings…", null, (_, _) => Dispatcher.Invoke(OpenSettingsWindow));
        menu.Items.Add(new Forms.ToolStripSeparator());
        menu.Items.Add("Quit Intip", null, (_, _) => Dispatcher.Invoke(Close));

        _trayIcon.ContextMenuStrip = menu;
        _trayIcon.MouseClick += (_, args) =>
        {
            if (args.Button == Forms.MouseButtons.Left)
            {
                Dispatcher.Invoke(() =>
                {
                    _isPinned = !_isExpanded;
                    SetExpanded(!_isExpanded);
                });
            }
        };
    }

    // ==================== SETTINGS WINDOW ====================
    private void OpenSettings_Click(object sender, RoutedEventArgs e)
    {
        e.Handled = true;
        OpenSettingsWindow();
    }

    private void OpenSettingsWindow()
    {
        if (_isScreenshotMode) return;

        if (_settingsWindow != null && _settingsWindow.IsVisible)
        {
            _settingsWindow.Activate();
            return;
        }

        _settingsWindow = new SettingsWindow(
            _state,
            onSettingsChanged: () => Dispatcher.Invoke(OnSettingsUpdated),
            onSyncCalendar: SyncCalendarFromSettingsAsync,
            onTestHud: () => Dispatcher.Invoke(() => ShowHudPill("New alert · Quiet by design", "#34D399")),
            onLaunchOcr: () => Dispatcher.Invoke(LaunchSnipOcr),
            onQuitApp: () => Dispatcher.Invoke(Close));

        _settingsWindow.Closed += (_, _) => _settingsWindow = null;
        _settingsWindow.Show();
        _settingsWindow.Activate();
    }

    private void OnSettingsUpdated()
    {
        _state.Settings.EnsureValidPages();
        _showLyricsInline = _state.Settings.ShowLyrics;
        if (!_pomoRunning) ResetPomodoroToCurrentMode();
        if (!_state.Settings.EnabledPages.Contains(_activePageId, StringComparer.OrdinalIgnoreCase))
            _activePageId = _state.Settings.EnabledPages[0];

        ApplyVisualStyle();
        RefreshAllViews();
        SwitchToPage(_activePageId);
        StateStore.Save(_state);
    }

    // ==================== WIN32 CLIPBOARD & HOTKEYS ====================
    private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (msg == Win32Helper.WM_CLIPBOARDUPDATE)
        {
            CaptureClipboardEntry();
        }
        else if (msg == Win32Helper.WM_HOTKEY)
        {
            int id = wParam.ToInt32();
            if (id == Win32Helper.HOTKEY_ASK_TOOLS)
            {
                handled = true;
                Dispatcher.Invoke(OpenQuickTools);
            }
            else if (id == Win32Helper.HOTKEY_SMART_OCR)
            {
                handled = true;
                Dispatcher.Invoke(LaunchSnipOcr);
            }
        }
        return IntPtr.Zero;
    }

    private void CaptureClipboardEntry()
    {
        try
        {
            if (System.Windows.Clipboard.ContainsText())
            {
                var txt = System.Windows.Clipboard.GetText()?.Trim();
                if (!string.IsNullOrWhiteSpace(txt))
                {
                    var existing = _state.ClipboardHistory.FirstOrDefault(c => c.Text == txt);
                    if (existing != null)
                    {
                        existing.CopiedAt = DateTime.Now;
                        _state.ClipboardHistory.Remove(existing);
                        _state.ClipboardHistory.Insert(0, existing);
                    }
                    else
                    {
                        _state.ClipboardHistory.Insert(0, new ClipboardEntry { Text = txt, CopiedAt = DateTime.Now });
                    }

                    var pinned = _state.ClipboardHistory.Where(c => c.IsPinned).ToList();
                    var unpinned = _state.ClipboardHistory.Where(c => !c.IsPinned).Take(_state.Settings.MaxClipboardItems).ToList();
                    _state.ClipboardHistory = pinned.Concat(unpinned).OrderByDescending(c => c.IsPinned).ThenByDescending(c => c.CopiedAt).ToList();

                    RenderClipboardList();
                    ShowHudPill("Copied to Shelf", "#34D399");
                    StateStore.Save(_state);
                }
            }
        }
        catch { }
    }

    // ==================== TIMERS & LIVE UPDATES ====================
    private void StartTimers()
    {
        _clockTimer.Interval = TimeSpan.FromSeconds(1);
        _clockTimer.Tick += ClockTimer_Tick;
        _clockTimer.Start();

        _animTimer.Interval = TimeSpan.FromMilliseconds(170);
        _animTimer.Tick += (_, _) => AnimateFrame();
        _animTimer.Start();

        _springTimer.Interval = TimeSpan.FromMilliseconds(16);
        _springTimer.Tick += (_, _) => StepSpringPhysics();

        _mediaPollTimer.Interval = TimeSpan.FromSeconds(4);
        _mediaPollTimer.Tick += MediaPollTimer_Tick;
        _mediaPollTimer.Start();

        _collapseDelayTimer.Interval = TimeSpan.FromMilliseconds(_state.Settings.AnimationSpeed == "Fast" ? 180 : 360);
        _collapseDelayTimer.Tick += (_, _) =>
        {
            _collapseDelayTimer.Stop();
            if (!_isPinned && !IsMouseOver && !_isScreenshotMode)
                SetExpanded(false);
        };

        _hudDismissTimer.Interval = TimeSpan.FromSeconds(3.0);
        _hudDismissTimer.Tick += (_, _) =>
        {
            _hudDismissTimer.Stop();
            HudPillBorder.Visibility = Visibility.Collapsed;
        };
    }

    private void ClockTimer_Tick(object? sender, EventArgs e)
    {
        var now = DateTime.Now;
        CompactClockText.Text = now.ToString("HH:mm");
        CompactClockText.Visibility = _state.Settings.ShowDateTime ? Visibility.Visible : Visibility.Collapsed;

        // Caps Lock HUD indicator
        if (!_isScreenshotMode && _state.Settings.HudCapsLockIndicator)
        {
            bool caps = Win32Helper.IsCapsLockOn();
            if (caps != _lastCapsLockState)
            {
                _lastCapsLockState = caps;
                ShowHudPill(caps ? "Caps Lock On" : "Caps Lock Off", caps ? "#FBBF24" : "#94A3B8");
            }
        }

        // Pomodoro countdown
        if (_pomoRunning)
        {
            _pomoRemainingSec--;
            if (_pomoRemainingSec <= 0)
            {
                _pomoRunning = false;
                if (_state.Settings.ReminderSounds) TryPlayChime();
                if (_pomoMode == "Work")
                {
                    _state.CompletedPomodorosToday++;
                    _state.FocusMinutesToday += _state.Settings.PomodoroWorkMin;
                    ShowHudPill("Focus complete · Take a break", "#34D399");
                }
                else
                {
                    ShowHudPill("Break over · Ready to focus", "#60A5FA");
                }
                ResetPomodoroToCurrentMode();
                StateStore.Save(_state);
            }
            UpdatePomodoroDisplay();
        }

        // Synced lyrics progression
        if (_isPlaying && _lyrics.Count > 0)
        {
            _lyricTickCounter++;
            if (_lyricTickCounter >= 4)
            {
                _lyricTickCounter = 0;
                _lyricIndex = (_lyricIndex + 1) % _lyrics.Count;
                UpdateLyricsDisplay();
            }
        }

        // Water reminder
        if (!_isScreenshotMode && _state.Settings.WaterReminderEnabled &&
            (now - _lastWaterReminder).TotalMinutes >= Math.Max(15, _state.Settings.WaterReminderMinutes))
        {
            _lastWaterReminder = now;
            if (_state.Settings.ReminderSounds) TryPlayChime();
            ShowHudPill("Time to drink water", "#60A5FA");
        }

        // Prayer countdown & alerts
        UpdatePrayerDisplay(now);
        UpdateTodayAndCalendarDates(now);
        DrawCompactStatusRing();

        if (_activePageId == "Widgets")
            RenderWidgetsPage();

        // Auto-hide in fullscreen (Quiet by Design)
        if (!_isScreenshotMode && _state.Settings.AutoHideFullscreen && _hwnd != IntPtr.Zero)
        {
            bool fs = Win32Helper.IsForegroundAppFullscreen(_hwnd);
            if (fs && !_isHiddenByFullscreen)
            {
                _isHiddenByFullscreen = true;
                Opacity = 0;
                IsHitTestVisible = false;
            }
            else if (!fs && _isHiddenByFullscreen)
            {
                _isHiddenByFullscreen = false;
                Opacity = 1;
                IsHitTestVisible = true;
            }
        }
    }

    private void AnimateFrame()
    {
        _animTick++;

        // Minimal 3-bar equalizer (shown quietly while playing)
        if (_isPlaying)
        {
            EqPanel.Visibility = Visibility.Visible;
            EqBar1.Height = 4 + _rng.Next(8);
            EqBar2.Height = 6 + _rng.Next(9);
            EqBar3.Height = 4 + _rng.Next(7);
        }
        else
        {
            EqPanel.Visibility = _state.Settings.MinimalNotch && !_isExpanded ? Visibility.Collapsed : Visibility.Visible;
            EqBar1.Height = 3;
            EqBar2.Height = 3;
            EqBar3.Height = 3;
        }

        DrawMascot(_animTick);
    }

    private void MediaPollTimer_Tick(object? sender, EventArgs e)
    {
        if (_isScreenshotMode) return;

        var (vol, muted) = SystemAudioHelper.GetMasterVolume();
        _updatingVolumeSlider = true;
        VolumeSlider.Value = vol;
        VolumePercentText.Text = $"{vol}%";
        UpdateMuteIcon(muted || vol == 0);
        _updatingVolumeSlider = false;

        var session = Win32Helper.DetectActiveMediaSession();
        if (session.Found && (session.Title != _currentTitle || session.Artist != _currentArtist))
        {
            _currentTitle = session.Title;
            _currentArtist = session.Artist;
            _currentSource = session.Source;
            _isPlaying = true;
            UpdateMediaDisplay();
            _ = FetchLyricsForCurrentTrackAsync();
        }
    }

    // ==================== COMPACT STATUS RING & RING DRAWING ====================
    private void DrawCompactStatusRing()
    {
        StatusRingCanvas.Children.Clear();
        var mode = _state.Settings.StatusRingMode;
        if (mode == "None")
        {
            StatusRingCanvas.Visibility = Visibility.Collapsed;
            return;
        }

        StatusRingCanvas.Visibility = Visibility.Visible;
        double progress;
        WpfColor color;
        string tip;

        if (mode == "Tasks")
        {
            int total = _state.Todos.Count;
            int done = _state.Todos.Count(t => t.IsDone);
            progress = total == 0 ? 1.0 : done / (double)total;
            color = WpfColor.FromRgb(52, 211, 153);
            tip = $"Tasks done today: {done}/{total}";
        }
        else if (mode == "Battery")
        {
            var (pct, charging, _) = Win32Helper.GetBatteryStatus();
            progress = pct / 100.0;
            color = pct <= 20 ? WpfColor.FromRgb(251, 113, 133) : charging ? WpfColor.FromRgb(52, 211, 153) : WpfColor.FromRgb(96, 165, 250);
            tip = $"Battery: {pct}%{(charging ? " (Charging)" : "")}";
        }
        else // Water
        {
            progress = Math.Clamp(_state.Settings.WaterConsumedMl / (double)_state.Settings.WaterGoalMl, 0, 1);
            color = WpfColor.FromRgb(96, 165, 250);
            tip = $"Today's water: {_state.Settings.WaterConsumedMl / 1000.0:0.00} / {_state.Settings.WaterGoalLiters:0.0} L";
        }

        StatusRingCanvas.ToolTip = tip;
        DrawArcRing(StatusRingCanvas, 15, 2.0, progress, color, WpfColor.FromArgb(42, 255, 255, 255));
    }

    private static void DrawArcRing(Canvas canvas, double size, double stroke, double progress, WpfColor fg, WpfColor track)
    {
        canvas.Children.Clear();
        double r = (size - stroke) / 2.0;
        double cx = size / 2.0;
        double cy = size / 2.0;

        var bgCircle = new Ellipse
        {
            Width = size - stroke,
            Height = size - stroke,
            Stroke = new SolidColorBrush(track),
            StrokeThickness = stroke
        };
        Canvas.SetLeft(bgCircle, stroke / 2.0);
        Canvas.SetTop(bgCircle, stroke / 2.0);
        canvas.Children.Add(bgCircle);

        progress = Math.Clamp(progress, 0, 1);
        if (progress <= 0.005) return;

        if (progress >= 0.995)
        {
            var full = new Ellipse
            {
                Width = size - stroke,
                Height = size - stroke,
                Stroke = new SolidColorBrush(fg),
                StrokeThickness = stroke
            };
            Canvas.SetLeft(full, stroke / 2.0);
            Canvas.SetTop(full, stroke / 2.0);
            canvas.Children.Add(full);
            return;
        }

        double angleRad = (progress * 360.0 - 90.0) * Math.PI / 180.0;
        var startPt = new WpfPoint(cx, cy - r);
        var endPt = new WpfPoint(cx + r * Math.Cos(angleRad), cy + r * Math.Sin(angleRad));

        var fig = new PathFigure { StartPoint = startPt, IsClosed = false };
        fig.Segments.Add(new ArcSegment
        {
            Point = endPt,
            Size = new System.Windows.Size(r, r),
            IsLargeArc = progress > 0.5,
            SweepDirection = SweepDirection.Clockwise
        });

        var path = new System.Windows.Shapes.Path
        {
            Data = new PathGeometry([fig]),
            Stroke = new SolidColorBrush(fg),
            StrokeThickness = stroke,
            StrokeStartLineCap = PenLineCap.Round,
            StrokeEndLineCap = PenLineCap.Round
        };
        canvas.Children.Add(path);
    }

    // ==================== OPTIONAL MASCOT ====================
    private void DrawMascot(int tick)
    {
        MascotCanvas.Children.Clear();
        var type = _state.Settings.MascotType;
        if (type == "None")
        {
            MascotCanvas.Visibility = Visibility.Collapsed;
            return;
        }
        MascotCanvas.Visibility = Visibility.Visible;

        bool blink = (tick % 24) == 0;
        double bob = Math.Sin(tick * 0.45) * 1.0;

        if (type == "Cat")
        {
            MascotCanvas.Children.Add(new Polygon
            {
                Points = new PointCollection { new(3, 7 + bob), new(5.5, 2 + bob), new(8.5, 6 + bob) },
                Fill = new SolidColorBrush(WpfColor.FromRgb(226, 232, 240))
            });
            MascotCanvas.Children.Add(new Polygon
            {
                Points = new PointCollection { new(11.5, 6 + bob), new(14.5, 2 + bob), new(17, 7 + bob) },
                Fill = new SolidColorBrush(WpfColor.FromRgb(226, 232, 240))
            });
            var head = new Ellipse { Width = 14, Height = 10.5, Fill = new SolidColorBrush(WpfColor.FromRgb(226, 232, 240)) };
            Canvas.SetLeft(head, 3);
            Canvas.SetTop(head, 5.5 + bob);
            MascotCanvas.Children.Add(head);

            var eyeBrush = new SolidColorBrush(WpfColor.FromRgb(10, 12, 16));
            var lEye = new Ellipse { Width = 2.2, Height = blink ? 0.9 : 2.4, Fill = eyeBrush };
            var rEye = new Ellipse { Width = 2.2, Height = blink ? 0.9 : 2.4, Fill = eyeBrush };
            Canvas.SetLeft(lEye, 6.2); Canvas.SetTop(lEye, 9 + bob);
            Canvas.SetLeft(rEye, 11.4); Canvas.SetTop(rEye, 9 + bob);
            MascotCanvas.Children.Add(lEye);
            MascotCanvas.Children.Add(rEye);
        }
        else if (type == "Ghost")
        {
            var body = new Border { Width = 13, Height = 13, CornerRadius = new CornerRadius(7, 7, 2.5, 2.5), Background = new SolidColorBrush(WpfColor.FromRgb(147, 197, 253)) };
            Canvas.SetLeft(body, 3.5); Canvas.SetTop(body, 2.5 + bob);
            MascotCanvas.Children.Add(body);
            var eyeBrush = new SolidColorBrush(WpfColor.FromRgb(10, 12, 16));
            var lEye = new Ellipse { Width = 2.2, Height = blink ? 0.9 : 2.4, Fill = eyeBrush };
            var rEye = new Ellipse { Width = 2.2, Height = blink ? 0.9 : 2.4, Fill = eyeBrush };
            Canvas.SetLeft(lEye, 6.6); Canvas.SetTop(lEye, 6.8 + bob);
            Canvas.SetLeft(rEye, 11.2); Canvas.SetTop(rEye, 6.8 + bob);
            MascotCanvas.Children.Add(lEye);
            MascotCanvas.Children.Add(rEye);
        }
        else
        {
            double r = 10 + Math.Sin(tick * 0.5) * 1.4;
            var orb = new Ellipse { Width = r, Height = r, Fill = new RadialGradientBrush(WpfColor.FromRgb(191, 219, 254), WpfColor.FromRgb(59, 130, 246)) };
            Canvas.SetLeft(orb, (20 - r) / 2); Canvas.SetTop(orb, (18 - r) / 2);
            MascotCanvas.Children.Add(orb);
        }
    }

    // ==================== EXPAND / COLLAPSE & POSITIONING ====================
    private void SetExpanded(bool expand)
    {
        _isExpanded = expand;
        ExpandedPanel.Visibility = expand ? Visibility.Visible : Visibility.Collapsed;
        ExpandedCornerActions.Visibility = expand ? Visibility.Visible : Visibility.Collapsed;
        CompactPageLabel.Visibility = expand ? Visibility.Visible : Visibility.Collapsed;
        PinBtn.Content = _isPinned ? "•" : "◦";
        PinBtn.Foreground = _isPinned
            ? new SolidColorBrush(WpfColor.FromRgb(52, 211, 153))
            : new SolidColorBrush(WpfColor.FromRgb(142, 152, 168));
        PinBtn.ToolTip = _isPinned ? "Unpin (auto-collapse)" : "Keep notch open";

        if (!_isScreenshotMode)
            PositionNotchOnSelectedDisplay();
    }

    private void PositionNotchOnSelectedDisplay(bool immediate = false)
    {
        var screens = Forms.Screen.AllScreens;
        int idx = Math.Clamp(_state.Settings.SelectedDisplayIndex, 0, Math.Max(0, screens.Length - 1));
        var area = screens.Length > 0 ? screens[idx].Bounds : new System.Drawing.Rectangle(0, 0, 1920, 1080);

        double scale = _state.Settings.ScaleMultiplier;
        bool minimal = _state.Settings.MinimalNotch && !_isPlaying;

        double compactW = minimal ? MinimalPillWidth : (_isPlaying ? ActivePillWidth : ClosedPillWidth);
        double compactH = minimal ? MinimalPillHeight : ClosedPillHeight;
        CompactBar.Height = compactH;

        bool tallLyrics = _isExpanded && _activePageId == "Music" && _showLyricsInline && _state.Settings.ShowLyrics;
        double expandedH = tallLyrics ? ExpandedNotchHeightLyrics : ExpandedNotchHeightStandard;

        _targetW = (_isExpanded ? Math.Round(ExpandedNotchWidth * scale) : Math.Round(compactW * scale)) + 24;
        _targetH = (_isExpanded ? Math.Max(ExpandedNotchHeightLyrics, expandedH) : compactH) + 18;

        double radius = _isExpanded ? ExpandedCornerRadius : CompactCornerRadius;
        bool isFloating = _state.Settings.NotchStyle == "Floating";
        NotchShell.CornerRadius = isFloating
            ? new CornerRadius(radius)
            : new CornerRadius(0, 0, radius, radius);

        if (immediate || _isInitializing)
        {
            _springW = _targetW;
            _springH = _targetH;
            _springWVel = 0;
            _springHVel = 0;
            ApplyWindowRect(area, _springW, _springH);
        }
        else
        {
            _lastSpringTick = DateTime.UtcNow;
            if (!_springTimer.IsEnabled)
                _springTimer.Start();
        }
    }

    private void StepSpringPhysics()
    {
        var now = DateTime.UtcNow;
        double dt = Math.Clamp((now - _lastSpringTick).TotalSeconds, 0.004, 0.033);
        _lastSpringTick = now;

        if (_state.Settings.AnimationSpeed == "Fast")
            dt *= FastAnimMultiplier; // 1.35x from 0x14005dcd2

        bool settledW = StepSingleSpring(ref _springW, ref _springWVel, _targetW, dt);
        bool settledH = StepSingleSpring(ref _springH, ref _springHVel, _targetH, dt);

        var screens = Forms.Screen.AllScreens;
        int idx = Math.Clamp(_state.Settings.SelectedDisplayIndex, 0, Math.Max(0, screens.Length - 1));
        var area = screens.Length > 0 ? screens[idx].Bounds : new System.Drawing.Rectangle(0, 0, 1920, 1080);
        ApplyWindowRect(area, _springW, _springH);

        if (settledW && settledH)
            _springTimer.Stop();
    }

    private static bool StepSingleSpring(ref double pos, ref double vel, double target, double dt)
    {
        bool closing = target < pos;
        double k = closing ? CloseSpringK : OpenSpringK; // 520.0 vs 260.0 (0x140096031 / 0x14009603c)
        double c = closing ? CloseSpringC : OpenSpringC; // 45.6 vs 32.2 (0x140096014 / 0x14009601e)

        double accel = -k * (pos - target) - c * vel;
        vel += accel * dt;
        pos += vel * dt;

        if (Math.Abs(pos - target) < SpringPosEps && Math.Abs(vel) < SpringVelEps)
        {
            pos = target;
            vel = 0;
            return true;
        }
        return false;
    }

    private void ApplyWindowRect(System.Drawing.Rectangle area, double w, double h)
    {
        Width = Math.Max(120, Math.Round(w));
        Height = Math.Max(36, Math.Round(h));

        var dpi = VisualTreeHelper.GetDpi(this);
        double screenLeftDip = area.Left / dpi.DpiScaleX;
        double screenTopDip = area.Top / dpi.DpiScaleY;
        double screenWidthDip = area.Width / dpi.DpiScaleX;

        Left = screenLeftDip + (screenWidthDip - Width) / 2.0;
        Top = _state.Settings.NotchStyle == "Floating" ? screenTopDip + 8 : screenTopDip;
    }

    private void ApplyVisualStyle()
    {
        var s = _state.Settings;
        bool isFloating = s.NotchStyle == "Floating";
        double radius = _isExpanded ? ExpandedCornerRadius : CompactCornerRadius;

        NotchShell.CornerRadius = isFloating ? new CornerRadius(radius) : new CornerRadius(0, 0, radius, radius);
        NotchShell.BorderThickness = isFloating ? new Thickness(1) : new Thickness(1, 0, 1, 1);
        NotchShell.Margin = isFloating ? new Thickness(12, 6, 12, 14) : new Thickness(12, 0, 12, 14);
        GlassSheen.Visibility = s.FrostedGlass ? Visibility.Visible : Visibility.Collapsed;

        NotchShell.Background = s.ThemeStyle switch
        {
            "FrostedGlass" => new SolidColorBrush(WpfColor.FromArgb(224, 15, 20, 30)),
            "Midnight" => new SolidColorBrush(WpfColor.FromArgb(242, 10, 15, 30)),
            "WarmSlate" => new SolidColorBrush(WpfColor.FromArgb(242, 22, 22, 27)),
            _ => new SolidColorBrush(WpfColor.FromArgb(246, 9, 11, 16)) // Obsidian (default)
        };

        NotchShell.BorderBrush = s.FrostedGlass
            ? new SolidColorBrush(WpfColor.FromArgb(40, 255, 255, 255))
            : new SolidColorBrush(WpfColor.FromArgb(24, 255, 255, 255));

        _collapseDelayTimer.Interval = TimeSpan.FromMilliseconds(s.AnimationSpeed == "Fast" ? 180 : 360);

        UpdateLyricsLayout();
        DrawCompactStatusRing();

        if (!_isScreenshotMode)
            PositionNotchOnSelectedDisplay(immediate: false);
    }

    private void ShowHudPill(string message, string hexAccent = "#34D399")
    {
        if (!_state.Settings.ShowHudPills || _isScreenshotMode) return;

        var color = (WpfColor)System.Windows.Media.ColorConverter.ConvertFromString(hexAccent);
        HudPillDot.Fill = new SolidColorBrush(color);
        HudPillText.Text = _state.Settings.ShowMessagePreview ? message : "Notification";
        HudPillBorder.Visibility = Visibility.Visible;

        _hudDismissTimer.Stop();
        _hudDismissTimer.Start();
    }

    private static void TryPlayChime()
    {
        try { SystemSounds.Asterisk.Play(); } catch { }
    }

    // ==================== PAGE NAVIGATION & BOTTOM DOTS ====================
    private void SwitchToPage(string pageId)
    {
        _activePageId = pageId;
        CompactPageLabel.Text = PageCatalog.Get(pageId).Title;

        PageMusic.Visibility = pageId == "Music" ? Visibility.Visible : Visibility.Collapsed;
        PagePomodoro.Visibility = pageId == "Pomodoro" ? Visibility.Visible : Visibility.Collapsed;
        PageWater.Visibility = pageId == "Water" ? Visibility.Visible : Visibility.Collapsed;
        PageTodo.Visibility = pageId == "Todo" ? Visibility.Visible : Visibility.Collapsed;
        PageShelf.Visibility = pageId == "Shelf" ? Visibility.Visible : Visibility.Collapsed;
        PageToday.Visibility = pageId == "Today" ? Visibility.Visible : Visibility.Collapsed;
        PageWidgets.Visibility = pageId == "Widgets" ? Visibility.Visible : Visibility.Collapsed;
        PageCalendar.Visibility = pageId == "Calendar" ? Visibility.Visible : Visibility.Collapsed;
        PagePrayer.Visibility = pageId == "Prayer" ? Visibility.Visible : Visibility.Collapsed;
        PageTools.Visibility = pageId == "Tools" ? Visibility.Visible : Visibility.Collapsed;

        if (pageId == "Widgets") RenderWidgetsPage();
        if (pageId == "Today") UpdateTodaySummary();
        RenderPageDots();
    }

    private void RenderPageDots()
    {
        PageDotsPanel.Children.Clear();
        var pages = _state.Settings.EnabledPages;
        bool showIcons = _dotsHovered && _state.Settings.ShowPageIconsOnHover;

        foreach (var id in pages)
        {
            var meta = PageCatalog.Get(id);
            bool isActive = id.Equals(_activePageId, StringComparison.OrdinalIgnoreCase);

            var btn = new System.Windows.Controls.Button
            {
                Cursor = System.Windows.Input.Cursors.Hand,
                Background = WpfBrushes.Transparent,
                BorderThickness = new Thickness(0),
                Padding = new Thickness(4, 2, 4, 2),
                ToolTip = meta.Title,
                Tag = id
            };

            if (showIcons)
            {
                var chip = new Border
                {
                    Background = isActive ? new SolidColorBrush(WpfColor.FromArgb(40, 255, 255, 255)) : WpfBrushes.Transparent,
                    CornerRadius = new CornerRadius(7),
                    Padding = new Thickness(6, 1.5, 6, 1.5),
                    Child = new TextBlock
                    {
                        Text = $"{meta.Icon} {meta.Title}",
                        FontSize = 10,
                        FontWeight = isActive ? FontWeights.SemiBold : FontWeights.Normal,
                        Foreground = isActive ? WpfBrushes.White : new SolidColorBrush(WpfColor.FromRgb(138, 148, 164))
                    }
                };
                btn.Content = chip;
            }
            else
            {
                var dot = new Border
                {
                    Width = isActive ? 16 : 5,
                    Height = 5,
                    Margin = new Thickness(3, 0, 3, 0),
                    CornerRadius = new CornerRadius(2.5),
                    Background = isActive
                        ? new SolidColorBrush(WpfColor.FromRgb(241, 245, 249))
                        : new SolidColorBrush(WpfColor.FromArgb(68, 255, 255, 255))
                };
                btn.Content = dot;
            }

            btn.Template = CreateCleanButtonTemplate();
            btn.Click += (_, _) => SwitchToPage(id);
            PageDotsPanel.Children.Add(btn);
        }
    }

    private static ControlTemplate CreateCleanButtonTemplate()
    {
        var tpl = new ControlTemplate(typeof(System.Windows.Controls.Button));
        var presenter = new FrameworkElementFactory(typeof(ContentPresenter));
        presenter.SetValue(FrameworkElement.HorizontalAlignmentProperty, System.Windows.HorizontalAlignment.Center);
        presenter.SetValue(FrameworkElement.VerticalAlignmentProperty, VerticalAlignment.Center);
        tpl.VisualTree = presenter;
        return tpl;
    }

    private void PageDots_MouseEnter(object sender, System.Windows.Input.MouseEventArgs e)
    {
        _dotsHovered = true;
        RenderPageDots();
    }

    private void PageDots_MouseLeave(object sender, System.Windows.Input.MouseEventArgs e)
    {
        _dotsHovered = false;
        RenderPageDots();
    }

    private void Window_PreviewMouseWheel(object sender, MouseWheelEventArgs e)
    {
        if (!_isExpanded || _state.Settings.EnabledPages.Count <= 1) return;
        // Only page-switch when not scrolling inside a text box
        if (Keyboard.FocusedElement is System.Windows.Controls.TextBox) return;

        var pages = _state.Settings.EnabledPages;
        int idx = pages.FindIndex(p => p.Equals(_activePageId, StringComparison.OrdinalIgnoreCase));
        if (idx < 0) idx = 0;
        idx = e.Delta < 0 ? (idx + 1) % pages.Count : (idx - 1 + pages.Count) % pages.Count;
        SwitchToPage(pages[idx]);
    }

    // ==================== HOVER / CLICK / PIN ====================
    private void Window_MouseEnter(object sender, System.Windows.Input.MouseEventArgs e)
    {
        _collapseDelayTimer.Stop();
        if (!_isExpanded && !_isScreenshotMode && _state.Settings.OpenTrigger == "Hover")
            SetExpanded(true);
    }

    private void Window_MouseLeave(object sender, System.Windows.Input.MouseEventArgs e)
    {
        if (!_isPinned && !_isScreenshotMode)
            _collapseDelayTimer.Start();
    }

    private void CompactBar_MouseDown(object sender, MouseButtonEventArgs e)
    {
        if (e.ClickCount == 1)
        {
            if (!_isExpanded)
            {
                _isPinned = _state.Settings.OpenTrigger == "Click";
                SetExpanded(true);
            }
            else
            {
                _isPinned = false;
                SetExpanded(false);
            }
        }
    }

    private void PinBtn_Click(object sender, RoutedEventArgs e)
    {
        e.Handled = true;
        _isPinned = !_isPinned;
        if (_isPinned && !_isExpanded) SetExpanded(true);
        PinBtn.Content = _isPinned ? "•" : "◦";
        PinBtn.Foreground = _isPinned
            ? new SolidColorBrush(WpfColor.FromRgb(52, 211, 153))
            : new SolidColorBrush(WpfColor.FromRgb(142, 152, 168));
    }

    private void QuickToolsCorner_Click(object sender, RoutedEventArgs e)
    {
        e.Handled = true;
        OpenQuickTools();
    }

    private void OpenQuickTools()
    {
        _isPinned = true;
        SetExpanded(true);
        SwitchToPage("Tools");
        SmartCommandBox.Focus();
        SmartCommandBox.SelectAll();
    }

    // ==================== INITIALIZATION & FULL REFRESH ====================
    private void InitVolumeAndBackgroundData()
    {
        var (vol, muted) = _isScreenshotMode ? (68, false) : SystemAudioHelper.GetMasterVolume();
        _updatingVolumeSlider = true;
        VolumeSlider.Value = vol;
        VolumePercentText.Text = $"{vol}%";
        UpdateMuteIcon(muted || vol == 0);
        _updatingVolumeSlider = false;

        SmartResultBox.Text = UtilityServices.EvaluateSmartInput(SmartCommandBox.Text);
        if (!_isScreenshotMode)
        {
            _ = UtilityServices.RefreshCurrencyRatesAsync();
            _ = UtilityServices.FetchWeatherAsync(_state.Settings.PrayerLat, _state.Settings.PrayerLon);
        }
    }

    private void RefreshAllViews()
    {
        UpdateMediaDisplay();
        UpdateLyricsDisplay();
        UpdateLyricsLayout();
        UpdatePomodoroDisplay();
        UpdateWaterDisplay();
        UpdatePrayerDisplay(DateTime.Now);
        UpdateTodayAndCalendarDates(DateTime.Now);
        RenderShelfList();
        RenderClipboardList();
        RenderTodoLists();
        RenderCalendarList();
        RenderWidgetsPage();
        DrawCompactStatusRing();
        RenderPageDots();
    }

    // ==================== MEDIA & SYNCED LYRICS ====================
    private void UpdateMediaDisplay()
    {
        MediaTrackTitle.Text = _currentTitle;
        MediaTrackArtist.Text = _currentArtist;
        MediaSourceLabel.Text = _currentSource;
        MediaPlayIcon.Data = Geometry.Parse(_isPlaying
            ? "M2,1 L4.5,1 L4.5,11 L2,11 Z M7.5,1 L10,1 L10,11 L7.5,11 Z"
            : "M2.5,1 L10.5,6 L2.5,11 Z");
    }

    private void UpdateMuteIcon(bool muted)
    {
        MuteIconPath.Data = Geometry.Parse(muted
            ? "M1,4.5 L3.6,4.5 L7,1.8 L7,10.2 L3.6,7.5 L1,7.5 Z M9,4 L11.5,8 M11.5,4 L9,8"
            : "M1,4.5 L3.6,4.5 L7,1.8 L7,10.2 L3.6,7.5 L1,7.5 Z M9,3.5 C10.3,4.8 10.3,7.2 9,8.5");
    }

    private void UpdateLyricsLayout()
    {
        bool show = _showLyricsInline && _state.Settings.ShowLyrics;
        LyricsPane.Visibility = show ? Visibility.Visible : Visibility.Collapsed;
        MusicLyricsCol.Width = show ? new GridLength(1.05, GridUnitType.Star) : new GridLength(0);
        LyricsToggleBtn.Style = (Style)FindResource(show ? "SegBtnActive" : "SegBtn");
    }

    private void ToggleLyricsInline_Click(object sender, RoutedEventArgs e)
    {
        _showLyricsInline = !_showLyricsInline;
        if (_showLyricsInline && !_state.Settings.ShowLyrics)
        {
            _state.Settings.ShowLyrics = true;
            StateStore.Save(_state);
        }
        UpdateLyricsLayout();
    }

    private void LyricsPane_Click(object sender, MouseButtonEventArgs e)
    {
        if (_lyrics.Count == 0) return;
        _lyricIndex = (_lyricIndex + 1) % _lyrics.Count;
        UpdateLyricsDisplay();
    }

    private void UpdateLyricsDisplay()
    {
        if (_lyrics.Count == 0) return;
        int cur = Math.Clamp(_lyricIndex, 0, _lyrics.Count - 1);
        LyricPrevText.Text = cur > 0 ? _lyrics[cur - 1].Text : "";
        LyricActiveText.Text = _lyrics[cur].Text;
        LyricNextText.Text = cur + 1 < _lyrics.Count ? _lyrics[cur + 1].Text : "";
    }

    private void MediaPlayPause_Click(object sender, RoutedEventArgs e)
    {
        _isPlaying = !_isPlaying;
        Win32Helper.SendMediaPlayPause();
        UpdateMediaDisplay();
    }

    private void MediaNext_Click(object sender, RoutedEventArgs e)
    {
        Win32Helper.SendMediaNext();
        _lyricIndex = 0;
        UpdateLyricsDisplay();
    }

    private void MediaPrev_Click(object sender, RoutedEventArgs e)
    {
        Win32Helper.SendMediaPrev();
        _lyricIndex = 0;
        UpdateLyricsDisplay();
    }

    private void VolumeSlider_ValueChanged(object sender, RoutedPropertyChangedEventArgs<double> e)
    {
        if (_updatingVolumeSlider || _isInitializing) return;
        int v = (int)Math.Round(e.NewValue);
        VolumePercentText.Text = $"{v}%";
        SystemAudioHelper.SetMasterVolume(v);
        UpdateMuteIcon(v == 0);
    }

    private void VolumeMute_Click(object sender, RoutedEventArgs e)
    {
        SystemAudioHelper.ToggleMute();
        var (vol, muted) = SystemAudioHelper.GetMasterVolume();
        UpdateMuteIcon(muted || vol == 0);
        ShowHudPill(muted ? "Muted" : $"Volume {vol}%", "#60A5FA");
    }

    private async Task FetchLyricsForCurrentTrackAsync()
    {
        var fetched = await UtilityServices.FetchSyncedLyricsAsync(_currentTitle, _currentArtist);
        if (fetched.Count > 0)
        {
            _lyrics = fetched;
            _lyricIndex = Math.Min(1, _lyrics.Count - 1);
            UpdateLyricsDisplay();
        }
    }

    // ==================== POMODORO ====================
    private void UpdatePomodoroDisplay()
    {
        var ts = TimeSpan.FromSeconds(Math.Max(0, _pomoRemainingSec));
        var formatted = $"{(int)ts.TotalMinutes:00}:{ts.Seconds:00}";
        PomoBigTimerText.Text = formatted;
        CompactTimerText.Text = formatted;
        CompactTimerPill.Visibility = _pomoRunning ? Visibility.Visible : Visibility.Collapsed;
        PomoStartBtn.Content = _pomoRunning ? "Pause" : _pomoMode == "Work" ? "Start Focus" : "Start Break";
        PomoSessionsText.Text = $"{_state.CompletedPomodorosToday} done";
        PomoSubtitleText.Text = $"{_state.Settings.PomodoroWorkMin}m / {_state.Settings.PomodoroShortMin}m / {_state.Settings.PomodoroLongMin}m · Edit in Settings";

        double progress = _pomoTotalSec > 0 ? 1.0 - (_pomoRemainingSec / (double)_pomoTotalSec) : 0;
        var ringColor = _pomoMode == "Work" ? WpfColor.FromRgb(52, 211, 153) : WpfColor.FromRgb(96, 165, 250);
        DrawArcRing(PomoRingCanvas, 106, 5.5, _pomoRunning ? Math.Max(0.03, progress) : 1.0, ringColor, WpfColor.FromArgb(26, 255, 255, 255));
    }

    private void ResetPomodoroToCurrentMode()
    {
        int mins = _pomoMode switch
        {
            "Short" => _state.Settings.PomodoroShortMin,
            "Long" => _state.Settings.PomodoroLongMin,
            _ => _state.Settings.PomodoroWorkMin
        };
        _pomoTotalSec = Math.Max(1, mins) * 60;
        _pomoRemainingSec = _pomoTotalSec;
        UpdatePomodoroDisplay();
    }

    private void PomoMode_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not System.Windows.Controls.Button btn || btn.Tag is not string mode) return;
        _pomoMode = mode;
        _pomoRunning = false;

        var active = (Style)FindResource("SegBtnActive");
        var normal = (Style)FindResource("SegBtn");
        PomoModeWorkBtn.Style = mode == "Work" ? active : normal;
        PomoModeShortBtn.Style = mode == "Short" ? active : normal;
        PomoModeLongBtn.Style = mode == "Long" ? active : normal;

        ResetPomodoroToCurrentMode();
    }

    private void PomodoroToggle_Click(object sender, RoutedEventArgs e)
    {
        _pomoRunning = !_pomoRunning;
        UpdatePomodoroDisplay();
        ShowHudPill(_pomoRunning ? $"{_pomoMode} started" : "Timer paused", "#34D399");
    }

    private void PomodoroReset_Click(object sender, RoutedEventArgs e)
    {
        _pomoRunning = false;
        ResetPomodoroToCurrentMode();
    }

    // ==================== WATER ====================
    private void UpdateWaterDisplay()
    {
        int ml = _state.Settings.WaterConsumedMl;
        int goalMl = _state.Settings.WaterGoalMl;
        int cup = Math.Max(50, _state.Settings.WaterBottleMl);
        double ratio = Math.Clamp(ml / (double)goalMl, 0, 1);
        int pct = (int)Math.Round(ratio * 100);
        int remainingDrinks = (int)Math.Ceiling(Math.Max(0, goalMl - ml) / (double)cup);

        WaterPercentText.Text = $"{pct}%";
        WaterSummaryText.Text = $"{ml / 1000.0:0.00} / {_state.Settings.WaterGoalLiters:0.0} L";
        WaterSubText.Text = remainingDrinks == 0
            ? "Daily hydration goal reached!"
            : $"{remainingDrinks} drink{(remainingDrinks == 1 ? "" : "s")} left to reach your goal";
        WaterDrinkBtn.Content = $"+ {cup} ml";

        DrawArcRing(WaterRingCanvas, 104, 5.5, ratio, WpfColor.FromRgb(96, 165, 250), WpfColor.FromArgb(26, 255, 255, 255));
        DrawCompactStatusRing();
        UpdateTodaySummary();
    }

    private void WaterAdd_Click(object sender, RoutedEventArgs e)
    {
        _state.Settings.WaterConsumedMl += Math.Max(50, _state.Settings.WaterBottleMl);
        UpdateWaterDisplay();
        StateStore.Save(_state);
        ShowHudPill($"Water: {_state.Settings.WaterConsumedMl / 1000.0:0.00} / {_state.Settings.WaterGoalLiters:0.0} L", "#60A5FA");
    }

    private void WaterSub_Click(object sender, RoutedEventArgs e)
    {
        _state.Settings.WaterConsumedMl = Math.Max(0, _state.Settings.WaterConsumedMl - Math.Max(50, _state.Settings.WaterBottleMl));
        UpdateWaterDisplay();
        StateStore.Save(_state);
    }

    // ==================== TO-DO ====================
    private void NewTodoBox_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key == Key.Enter) AddTodoFromBox();
    }

    private void AddTodo_Click(object sender, RoutedEventArgs e) => AddTodoFromBox();

    private void AddTodoFromBox()
    {
        var txt = NewTodoBox.Text.Trim();
        if (string.IsNullOrEmpty(txt)) return;
        _state.Todos.Insert(0, new TodoItem { Title = txt, DueLabel = "Today" });
        NewTodoBox.Text = "";
        RenderTodoLists();
        DrawCompactStatusRing();
        StateStore.Save(_state);
    }

    private void RenderTodoLists()
    {
        TodoListPanel.Children.Clear();
        if (_state.Todos.Count == 0)
        {
            TodoListPanel.Children.Add(new TextBlock
            {
                Text = "No tasks left today. Enjoy the calm.",
                Foreground = new SolidColorBrush(WpfColor.FromRgb(110, 122, 140)),
                FontSize = 11.5,
                Margin = new Thickness(4, 16, 0, 0)
            });
        }
        else
        {
            foreach (var item in _state.Todos)
            {
                var row = new Border
                {
                    Background = new SolidColorBrush(WpfColor.FromArgb(14, 255, 255, 255)),
                    CornerRadius = new CornerRadius(8),
                    Padding = new Thickness(9, 5, 6, 5),
                    Margin = new Thickness(0, 0, 0, 5)
                };

                var grid = new Grid();
                grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

                var cb = new System.Windows.Controls.CheckBox
                {
                    IsChecked = item.IsDone,
                    Content = item.Title,
                    Foreground = item.IsDone ? new SolidColorBrush(WpfColor.FromRgb(100, 112, 128)) : WpfBrushes.White,
                    FontSize = 11.5,
                    VerticalContentAlignment = VerticalAlignment.Center
                };
                cb.Checked += (_, _) => { item.IsDone = true; RenderTodoLists(); DrawCompactStatusRing(); StateStore.Save(_state); };
                cb.Unchecked += (_, _) => { item.IsDone = false; RenderTodoLists(); DrawCompactStatusRing(); StateStore.Save(_state); };
                Grid.SetColumn(cb, 0);

                var del = new System.Windows.Controls.Button
                {
                    Content = "✕",
                    Style = (Style)FindResource("GhostIconBtn"),
                    Width = 20, Height = 20, FontSize = 9.5
                };
                del.Click += (_, _) => { _state.Todos.Remove(item); RenderTodoLists(); DrawCompactStatusRing(); StateStore.Save(_state); };
                Grid.SetColumn(del, 1);

                grid.Children.Add(cb);
                grid.Children.Add(del);
                row.Child = grid;
                TodoListPanel.Children.Add(row);
            }
        }
        UpdateTodaySummary();
    }

    // ==================== SHELF (FILES / CLIPBOARD SWITCHER) ====================
    private void ShelfSubTab_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not System.Windows.Controls.Button b || b.Tag is not string tag) return;
        bool files = tag == "Files";
        var active = (Style)FindResource("SegBtnActive");
        var normal = (Style)FindResource("SegBtn");

        ShelfTabFilesBtn.Style = files ? active : normal;
        ShelfTabClipBtn.Style = files ? normal : active;
        ShelfFilesActions.Visibility = files ? Visibility.Visible : Visibility.Collapsed;
        ShelfClipActions.Visibility = files ? Visibility.Collapsed : Visibility.Visible;
        ShelfFilesPanel.Visibility = files ? Visibility.Visible : Visibility.Collapsed;
        ShelfClipPanel.Visibility = files ? Visibility.Collapsed : Visibility.Visible;
    }

    private void Window_DragEnter(object sender, System.Windows.DragEventArgs e)
    {
        if (e.Data.GetDataPresent(System.Windows.DataFormats.FileDrop))
        {
            e.Effects = System.Windows.DragDropEffects.Copy;
            if (!_isExpanded) SetExpanded(true);
            SwitchToPage("Shelf");
            ShelfSubTab_Click(ShelfTabFilesBtn, new RoutedEventArgs());
        }
    }

    private void Window_Drop(object sender, System.Windows.DragEventArgs e)
    {
        if (e.Data.GetDataPresent(System.Windows.DataFormats.FileDrop))
        {
            var files = (string[]?)e.Data.GetData(System.Windows.DataFormats.FileDrop);
            if (files != null && files.Length > 0) AddFilesToShelf(files);
        }
    }

    private void AddFilesToShelf(IEnumerable<string> paths)
    {
        int added = 0;
        foreach (var path in paths)
        {
            if (string.IsNullOrWhiteSpace(path)) continue;
            if (_state.Shelf.Any(s => s.FullPath.Equals(path, StringComparison.OrdinalIgnoreCase))) continue;

            long size = File.Exists(path) ? new FileInfo(path).Length : 0;
            _state.Shelf.Insert(0, new ShelfItem
            {
                FullPath = path,
                FileName = System.IO.Path.GetFileName(path),
                SizeBytes = size,
                AddedAt = DateTime.Now
            });
            added++;
        }

        if (added > 0)
        {
            RenderShelfList();
            StateStore.Save(_state);
            ShowHudPill($"Added {added} file(s) to Shelf", "#60A5FA");
        }
    }

    private void ShelfAddFile_Click(object sender, RoutedEventArgs e)
    {
        var dlg = new Microsoft.Win32.OpenFileDialog { Multiselect = true, Title = "Add files to Shelf" };
        if (dlg.ShowDialog() == true) AddFilesToShelf(dlg.FileNames);
    }

    private void ShelfClear_Click(object sender, RoutedEventArgs e)
    {
        _state.Shelf.Clear();
        RenderShelfList();
        StateStore.Save(_state);
    }

    private void RenderShelfList()
    {
        ShelfItemsPanel.Children.Clear();
        ShelfEmptyHint.Visibility = _state.Shelf.Count == 0 ? Visibility.Visible : Visibility.Collapsed;

        foreach (var item in _state.Shelf)
        {
            var card = new Border
            {
                Background = new SolidColorBrush(WpfColor.FromArgb(18, 255, 255, 255)),
                CornerRadius = new CornerRadius(9),
                Padding = new Thickness(9, 5, 7, 5),
                Margin = new Thickness(0, 0, 0, 5),
                Cursor = System.Windows.Input.Cursors.Hand,
                ToolTip = "Drag out into any app · Double-click to open"
            };

            card.PreviewMouseLeftButtonDown += (_, ev) =>
            {
                _shelfDragStart = ev.GetPosition(null);
                if (ev.ClickCount == 2 && File.Exists(item.FullPath))
                {
                    try { Process.Start(new ProcessStartInfo(item.FullPath) { UseShellExecute = true }); } catch { }
                }
            };

            card.MouseMove += (_, ev) =>
            {
                if (ev.LeftButton == MouseButtonState.Pressed)
                {
                    var pos = ev.GetPosition(null);
                    if (Math.Abs(pos.X - _shelfDragStart.X) > 6 || Math.Abs(pos.Y - _shelfDragStart.Y) > 6)
                    {
                        if (File.Exists(item.FullPath) || Directory.Exists(item.FullPath))
                        {
                            var data = new System.Windows.DataObject(System.Windows.DataFormats.FileDrop, new[] { item.FullPath });
                            DragDrop.DoDragDrop(card, data, System.Windows.DragDropEffects.Copy);
                        }
                    }
                }
            };

            var row = new Grid();
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var badge = new Border
            {
                Background = new SolidColorBrush(WpfColor.FromArgb(30, 255, 255, 255)),
                CornerRadius = new CornerRadius(5),
                Padding = new Thickness(5, 1.5, 5, 1.5),
                Margin = new Thickness(0, 0, 8, 0),
                VerticalAlignment = VerticalAlignment.Center,
                Child = new TextBlock { Text = item.ExtensionBadge, Foreground = WpfBrushes.White, FontSize = 9, FontWeight = FontWeights.Bold }
            };
            Grid.SetColumn(badge, 0);

            var info = new TextBlock
            {
                Text = $"{item.FileName}  ·  {item.SizeLabel}",
                Foreground = new SolidColorBrush(WpfColor.FromRgb(226, 232, 240)),
                FontSize = 11.5,
                TextTrimming = TextTrimming.CharacterEllipsis,
                VerticalAlignment = VerticalAlignment.Center
            };
            Grid.SetColumn(info, 1);

            var rem = new System.Windows.Controls.Button { Content = "✕", Style = (Style)FindResource("GhostIconBtn"), Width = 20, Height = 20, FontSize = 9.5 };
            rem.Click += (_, _) => { _state.Shelf.Remove(item); RenderShelfList(); StateStore.Save(_state); };
            Grid.SetColumn(rem, 2);

            row.Children.Add(badge);
            row.Children.Add(info);
            row.Children.Add(rem);
            card.Child = row;
            ShelfItemsPanel.Children.Add(card);
        }
    }

    private void ClipSearchBox_TextChanged(object sender, TextChangedEventArgs e) => RenderClipboardList();

    private void ClipClear_Click(object sender, RoutedEventArgs e)
    {
        _state.ClipboardHistory = _state.ClipboardHistory.Where(c => c.IsPinned).ToList();
        RenderClipboardList();
        StateStore.Save(_state);
    }

    private void RenderClipboardList()
    {
        ClipboardItemsPanel.Children.Clear();
        var query = ClipSearchBox?.Text?.Trim() ?? "";
        var items = string.IsNullOrEmpty(query)
            ? _state.ClipboardHistory
            : _state.ClipboardHistory.Where(c => c.Text.Contains(query, StringComparison.OrdinalIgnoreCase)).ToList();

        if (items.Count == 0)
        {
            ClipboardItemsPanel.Children.Add(new TextBlock
            {
                Text = "Copy some text — it will wait here, ready to paste again.",
                Foreground = new SolidColorBrush(WpfColor.FromRgb(110, 122, 140)),
                FontSize = 11.5,
                Margin = new Thickness(4, 16, 0, 0)
            });
            return;
        }

        foreach (var entry in items)
        {
            var card = new Border
            {
                Background = new SolidColorBrush(entry.IsPinned ? WpfColor.FromArgb(24, 52, 211, 153) : WpfColor.FromArgb(14, 255, 255, 255)),
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(9, 5, 6, 5),
                Margin = new Thickness(0, 0, 0, 4)
            };

            var row = new Grid();
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var textBtn = new TextBlock
            {
                Text = entry.Preview,
                Foreground = WpfBrushes.White,
                FontSize = 11.5,
                TextTrimming = TextTrimming.CharacterEllipsis,
                VerticalAlignment = VerticalAlignment.Center,
                Cursor = System.Windows.Input.Cursors.Hand
            };
            textBtn.MouseLeftButtonDown += (_, _) =>
            {
                try { System.Windows.Clipboard.SetText(entry.Text); } catch { }
                ShowHudPill("Copied", "#34D399");
            };
            Grid.SetColumn(textBtn, 0);

            var actions = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal };
            var pin = new System.Windows.Controls.Button { Content = entry.IsPinned ? "★" : "☆", Style = (Style)FindResource("GhostIconBtn"), Width = 20, Height = 20, FontSize = 10.5 };
            pin.Click += (_, _) => { entry.IsPinned = !entry.IsPinned; RenderClipboardList(); StateStore.Save(_state); };
            var del = new System.Windows.Controls.Button { Content = "✕", Style = (Style)FindResource("GhostIconBtn"), Width = 20, Height = 20, FontSize = 9.5 };
            del.Click += (_, _) => { _state.ClipboardHistory.Remove(entry); RenderClipboardList(); StateStore.Save(_state); };
            actions.Children.Add(pin);
            actions.Children.Add(del);
            Grid.SetColumn(actions, 1);

            row.Children.Add(textBtn);
            row.Children.Add(actions);
            card.Child = row;
            ClipboardItemsPanel.Children.Add(card);
        }
    }

    // ==================== TODAY, WIDGETS, CALENDAR, PRAYER ====================
    private void UpdateTodayAndCalendarDates(DateTime now)
    {
        TodayGreetingText.Text = now.Hour switch
        {
            < 12 => "Good morning",
            < 17 => "Good afternoon",
            _ => "Good evening"
        };
        TodayDateText.Text = now.ToString("dddd, MMM d");
        CalMonthLabel.Text = now.ToString("MMMM").ToUpperInvariant();
        CalDayNumLabel.Text = now.Day.ToString();
        CalWeekdayLabel.Text = now.ToString("dddd");
    }

    private void UpdateTodaySummary()
    {
        int remaining = _state.Todos.Count(t => !t.IsDone);
        TodayTasksSummary.Text = remaining == 0 ? "All tasks completed" : $"{remaining} task{(remaining == 1 ? "" : "s")} remaining";
        TodayFocusSummary.Text = $"{_state.FocusMinutesToday} min focused today";
        TodayWaterSummary.Text = $"{_state.Settings.WaterConsumedMl / 1000.0:0.00} / {_state.Settings.WaterGoalLiters:0.0} L water";
    }

    private void RenderWidgetsPage()
    {
        RenderSingleWidget(WidgetLeftHost, _state.Settings.LeftWidget);
        RenderSingleWidget(WidgetRightHost, _state.Settings.RightWidget);
    }

    private void RenderSingleWidget(StackPanel host, string widgetName)
    {
        host.Children.Clear();
        var now = DateTime.Now;

        host.Children.Add(new TextBlock
        {
            Text = widgetName.ToUpperInvariant(),
            Foreground = new SolidColorBrush(WpfColor.FromRgb(110, 122, 140)),
            FontSize = 9.5,
            FontWeight = FontWeights.Bold,
            Margin = new Thickness(0, 0, 0, 6)
        });

        switch (widgetName)
        {
            case "Weather":
                var w = UtilityServices.CachedWeather;
                host.Children.Add(new TextBlock { Text = $"{w.Icon}  {w.TempC:0}°C", Foreground = WpfBrushes.White, FontSize = 22, FontWeight = FontWeights.Bold });
                host.Children.Add(new TextBlock { Text = $"{w.Summary} · {_state.Settings.PrayerCity}", Foreground = new SolidColorBrush(WpfColor.FromRgb(148, 163, 184)), FontSize = 11, Margin = new Thickness(0, 3, 0, 0) });
                break;

            case "Focus today":
                host.Children.Add(new TextBlock { Text = $"{_state.FocusMinutesToday} min", Foreground = WpfBrushes.White, FontSize = 22, FontWeight = FontWeights.Bold });
                host.Children.Add(new TextBlock { Text = $"{_state.CompletedPomodorosToday} focus sessions completed", Foreground = new SolidColorBrush(WpfColor.FromRgb(148, 163, 184)), FontSize = 11, Margin = new Thickness(0, 3, 0, 0) });
                break;

            case "Next prayer":
                var sched = UtilityServices.ComputePrayerTimes(now, _state.Settings.PrayerLat, _state.Settings.PrayerLon, _state.Settings.PrayerMethod);
                var (next, rem) = UtilityServices.GetNextPrayer(sched, now);
                host.Children.Add(new TextBlock { Text = $"{next.Name} · {next.Time:hh\\:mm}", Foreground = WpfBrushes.White, FontSize = 19, FontWeight = FontWeights.Bold });
                host.Children.Add(new TextBlock { Text = $"in {(int)rem.TotalHours}h {rem.Minutes:00}m · {_state.Settings.PrayerCity}", Foreground = new SolidColorBrush(WpfColor.FromRgb(251, 191, 36)), FontSize = 11, Margin = new Thickness(0, 3, 0, 0) });
                break;

            case "World clock":
                var c1 = _state.Settings.WorldClockCity1;
                var c2 = _state.Settings.WorldClockCity2;
                host.Children.Add(new TextBlock { Text = $"{c1}   {UtilityServices.GetWorldClockTime(c1)}", Foreground = WpfBrushes.White, FontSize = 15, FontWeight = FontWeights.SemiBold, Margin = new Thickness(0, 0, 0, 4) });
                host.Children.Add(new TextBlock { Text = $"{c2}   {UtilityServices.GetWorldClockTime(c2)}", Foreground = new SolidColorBrush(WpfColor.FromRgb(165, 175, 190)), FontSize = 14 });
                break;

            case "Moon":
                var moon = UtilityServices.GetMoonPhase(now);
                host.Children.Add(new TextBlock { Text = $"{moon.Icon}  {moon.IlluminationPct}%", Foreground = WpfBrushes.White, FontSize = 21, FontWeight = FontWeights.Bold });
                host.Children.Add(new TextBlock { Text = moon.Name, Foreground = new SolidColorBrush(WpfColor.FromRgb(148, 163, 184)), FontSize = 11, Margin = new Thickness(0, 3, 0, 0) });
                break;

            case "Countdown":
                int daysLeft = 0;
                if (DateTime.TryParse(_state.Settings.CountdownDate, out var target))
                    daysLeft = Math.Max(0, (target.Date - DateTime.Today).Days);
                host.Children.Add(new TextBlock { Text = $"{daysLeft} days", Foreground = WpfBrushes.White, FontSize = 22, FontWeight = FontWeights.Bold });
                host.Children.Add(new TextBlock { Text = _state.Settings.CountdownTitle, Foreground = new SolidColorBrush(WpfColor.FromRgb(148, 163, 184)), FontSize = 11, Margin = new Thickness(0, 3, 0, 0) });
                break;

            default: // This week
                int done = _state.Todos.Count(t => t.IsDone);
                int total = _state.Todos.Count;
                host.Children.Add(new TextBlock { Text = $"{done} / {total} tasks", Foreground = WpfBrushes.White, FontSize = 21, FontWeight = FontWeights.Bold });
                host.Children.Add(new TextBlock { Text = $"{_state.Events.Count} upcoming events", Foreground = new SolidColorBrush(WpfColor.FromRgb(148, 163, 184)), FontSize = 11, Margin = new Thickness(0, 3, 0, 0) });
                break;
        }
    }

    private async Task SyncCalendarFromSettingsAsync()
    {
        var url = _state.Settings.CalendarIcsUrl;
        if (string.IsNullOrWhiteSpace(url))
        {
            ShowHudPill("Paste an iCal .ics link first", "#FBBF24");
            return;
        }
        var synced = await UtilityServices.FetchIcsEventsAsync(url);
        Dispatcher.Invoke(() =>
        {
            if (synced.Count > 0)
            {
                _state.Events.RemoveAll(ev => ev.Source == "Google Calendar");
                _state.Events.AddRange(synced);
                _state.Events = _state.Events.OrderBy(ev => ev.Start).ToList();
                RenderCalendarList();
                StateStore.Save(_state);
                ShowHudPill($"Synced {synced.Count} events", "#34D399");
            }
            else
            {
                ShowHudPill("No upcoming events found", "#FBBF24");
            }
        });
    }

    private void NewEventBox_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key == Key.Enter) AddLocalEventFromBox();
    }

    private void AddLocalEvent_Click(object sender, RoutedEventArgs e) => AddLocalEventFromBox();

    private void AddLocalEventFromBox()
    {
        var txt = NewEventBox.Text.Trim();
        if (string.IsNullOrEmpty(txt)) return;
        _state.Events.Add(new CalendarEventItem
        {
            Title = txt,
            Start = DateTime.Now.AddHours(1),
            End = DateTime.Now.AddHours(2),
            Source = "Local"
        });
        NewEventBox.Text = "";
        RenderCalendarList();
        StateStore.Save(_state);
    }

    private void RenderCalendarList()
    {
        CalendarEventsPanel.Children.Clear();
        var ordered = _state.Events.OrderBy(e => e.Start).ToList();
        var nextEv = ordered.FirstOrDefault(e => e.End >= DateTime.Now) ?? ordered.FirstOrDefault();
        TodayNextEventText.Text = nextEv != null ? $"{nextEv.Title} · {nextEv.Start:HH:mm}" : "Nothing scheduled";

        foreach (var ev in ordered.Take(6))
        {
            var card = new Border
            {
                Background = new SolidColorBrush(WpfColor.FromArgb(14, 255, 255, 255)),
                CornerRadius = new CornerRadius(7),
                Padding = new Thickness(8, 4.5, 6, 4.5),
                Margin = new Thickness(0, 0, 0, 4)
            };
            var row = new Grid();
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var stack = new StackPanel();
            stack.Children.Add(new TextBlock { Text = ev.Title, Foreground = WpfBrushes.White, FontSize = 11.5, FontWeight = FontWeights.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis });
            stack.Children.Add(new TextBlock { Text = $"{ev.Start:ddd HH:mm} - {ev.End:HH:mm}", Foreground = new SolidColorBrush(WpfColor.FromRgb(138, 148, 164)), FontSize = 9.5 });
            Grid.SetColumn(stack, 0);

            var del = new System.Windows.Controls.Button { Content = "✕", Style = (Style)FindResource("GhostIconBtn"), Width = 18, Height = 18, FontSize = 9 };
            del.Click += (_, _) => { _state.Events.Remove(ev); RenderCalendarList(); StateStore.Save(_state); };
            Grid.SetColumn(del, 1);

            row.Children.Add(stack);
            row.Children.Add(del);
            card.Child = row;
            CalendarEventsPanel.Children.Add(card);
        }
    }

    private void UpdatePrayerDisplay(DateTime now)
    {
        var s = _state.Settings;
        var schedule = UtilityServices.ComputePrayerTimes(now, s.PrayerLat, s.PrayerLon, s.PrayerMethod);
        var (next, rem) = UtilityServices.GetNextPrayer(schedule, now);

        PrayerCityLabel.Text = $"{s.PrayerCity.ToUpperInvariant()} · {s.PrayerMethod.ToUpperInvariant()}";
        PrayerNextLabel.Text = $"{next.Name} · {next.Time:hh\\:mm}";
        PrayerCountdownLabel.Text = $"in {(int)rem.TotalHours}h {rem.Minutes:00}m";

        var key = $"{now:yyyyMMdd}-{next.Name}";
        if (!_isScreenshotMode && s.PrayerAlertAtTime && rem.TotalMinutes <= 1 && _lastNotifiedPrayer != key)
        {
            _lastNotifiedPrayer = key;
            if (s.ReminderSounds) TryPlayChime();
            if (s.PrayerPauseMedia && _isPlaying)
            {
                _isPlaying = false;
                Win32Helper.SendMediaPlayPause();
                UpdateMediaDisplay();
            }
            ShowHudPill($"Time to pray · {next.Name}", "#FBBF24");
        }

        // Compact 5-column horizontal strip (Fajr, Dhuhr, Asr, Maghrib, Isha)
        PrayerStripGrid.Children.Clear();
        foreach (var item in schedule.Where(x => x.Name != "Sunrise"))
        {
            bool isNext = item.Name == next.Name;
            var pill = new Border
            {
                Background = new SolidColorBrush(isNext ? WpfColor.FromArgb(36, 96, 165, 250) : WpfColor.FromArgb(14, 255, 255, 255)),
                BorderBrush = new SolidColorBrush(isNext ? WpfColor.FromArgb(90, 96, 165, 250) : WpfColor.FromArgb(16, 255, 255, 255)),
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(9),
                Padding = new Thickness(4, 7, 4, 7),
                Margin = new Thickness(2.5, 0, 2.5, 0)
            };

            var stack = new StackPanel { HorizontalAlignment = System.Windows.HorizontalAlignment.Center };
            stack.Children.Add(new TextBlock
            {
                Text = item.Name,
                Foreground = isNext ? new SolidColorBrush(WpfColor.FromRgb(147, 197, 253)) : new SolidColorBrush(WpfColor.FromRgb(138, 148, 164)),
                FontSize = 10,
                FontWeight = FontWeights.SemiBold,
                HorizontalAlignment = System.Windows.HorizontalAlignment.Center
            });
            stack.Children.Add(new TextBlock
            {
                Text = $"{item.Time:hh\\:mm}",
                Foreground = WpfBrushes.White,
                FontSize = 13,
                FontWeight = FontWeights.Bold,
                HorizontalAlignment = System.Windows.HorizontalAlignment.Center,
                Margin = new Thickness(0, 3, 0, 0)
            });

            pill.Child = stack;
            PrayerStripGrid.Children.Add(pill);
        }
    }

    // ==================== QUICK TOOLS / SMART COMMAND & OCR ====================
    private void SmartCommandBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (SmartResultBox == null) return;
        var res = UtilityServices.EvaluateSmartInput(SmartCommandBox.Text);
        if (!string.IsNullOrEmpty(res))
            SmartResultBox.Text = res;
    }

    private async void SmartCommandBox_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key == Key.Enter)
        {
            var res = UtilityServices.EvaluateSmartInput(SmartCommandBox.Text);
            if (!string.IsNullOrEmpty(res))
            {
                SmartResultBox.Text = res;
            }
            else
            {
                await RunQuickTranslateAsync();
            }
        }
    }

    private void SmartPreset_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Content is string expr)
            SmartCommandBox.Text = expr;
    }

    private async void QuickTranslate_Click(object sender, RoutedEventArgs e) => await RunQuickTranslateAsync();

    private async Task RunQuickTranslateAsync()
    {
        var text = SmartCommandBox.Text.Trim();
        if (string.IsNullOrEmpty(text)) return;
        SmartResultBox.Text = "Translating…";
        // Auto toggle EN <-> ID cleanly
        string from = "en";
        string to = "id";
        if (text.Contains("apa", StringComparison.OrdinalIgnoreCase) || text.Contains("yang", StringComparison.OrdinalIgnoreCase) || text.Contains("tidak", StringComparison.OrdinalIgnoreCase))
        {
            from = "id";
            to = "en";
        }
        SmartResultBox.Text = await UtilityServices.TranslateAsync(text, from, to);
    }

    private void CopySmartResult_Click(object sender, RoutedEventArgs e)
    {
        try { System.Windows.Clipboard.SetText(SmartResultBox.Text); } catch { }
        ShowHudPill("Copied result", "#34D399");
    }

    private void StartSnipOcr_Click(object sender, RoutedEventArgs e) => LaunchSnipOcr();

    private async void LaunchSnipOcr()
    {
        if (_isScreenshotMode) return;
        Hide();
        await Task.Delay(120);

        var overlay = new SnipOverlayWindow();
        bool? ok = overlay.ShowDialog();
        Show();
        _isPinned = true;
        SetExpanded(true);
        SwitchToPage("Tools");

        if (ok == true && !string.IsNullOrEmpty(overlay.CapturedImagePath))
        {
            AddFilesToShelf([overlay.CapturedImagePath]);
            SmartResultBox.Text = "Reading text from screen…";
            var text = await UtilityServices.RunWindowsOcrAsync(overlay.CapturedImagePath);
            SmartResultBox.Text = text;
            try { System.Windows.Clipboard.SetText(text); } catch { }
            ShowHudPill("Copied from screen", "#34D399");
        }
    }
}
