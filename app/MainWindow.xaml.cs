using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;
using System.Windows.Threading;
using NotchFlow.Models;
using NotchFlow.Services;
using NotchFlow.Views;
using Forms = System.Windows.Forms;
using WpfBrushes = System.Windows.Media.Brushes;
using WpfColor = System.Windows.Media.Color;
using WpfPoint = System.Windows.Point;
using WpfRectangle = System.Windows.Shapes.Rectangle;

namespace NotchFlow;

public partial class MainWindow : Window
{
    private readonly string? _screenshotPath;
    private readonly bool _isScreenshotMode;
    private int _renderedFrames;
    private bool _screenshotSaved;
    private DispatcherTimer? _screenshotFallbackTimer;

    private AppState _state = new();
    private bool _isExpanded;
    private bool _isPinned;
    private bool _isHiddenByFullscreen;
    private bool _isInitializing = true;

    private readonly DispatcherTimer _clockTimer = new();
    private readonly DispatcherTimer _animTimer = new();
    private readonly DispatcherTimer _mediaPollTimer = new();
    private readonly DispatcherTimer _collapseDelayTimer = new();
    private readonly DispatcherTimer _hudDismissTimer = new();

    private HwndSource? _hwndSource;
    private IntPtr _hwnd;
    private Forms.NotifyIcon? _trayIcon;

    // Media & Synced Lyrics state
    private bool _isPlaying = true;
    private string _currentTitle = "Midnight Lo-Fi Flow";
    private string _currentArtist = "Ambient Studio · Ready";
    private string _currentSource = "Demo Preview";
    private List<LyricLine> _lyrics = new();
    private int _lyricIndex = 1;
    private int _lyricTickCounter;
    private bool _updatingVolumeSlider;

    // Pomodoro & Water reminder state
    private string _pomoMode = "Work";
    private int _pomoRemainingSec;
    private bool _pomoRunning;
    private DateTime _lastWaterReminder = DateTime.Now;
    private string _lastNotifiedPrayer = "";

    // Animation ticks
    private int _animTick;
    private readonly Random _rng = new();
    private WpfPoint _shelfDragStart;

    public MainWindow(string? screenshotPath = null)
    {
        InitializeComponent();
        _screenshotPath = screenshotPath;
        _isScreenshotMode = !string.IsNullOrWhiteSpace(screenshotPath);

        if (_isScreenshotMode)
        {
            ShowActivated = false;
            Topmost = false;
            ShowInTaskbar = false;
        }

        _state = StateStore.Load();
        _lyrics = UtilityServices.GetDefaultDemoLyrics();
        _pomoRemainingSec = _state.Settings.PomodoroWorkMin * 60;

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
        }
    }

    private void MainWindow_Loaded(object sender, RoutedEventArgs e)
    {
        InitControlsFromState();
        ApplyVisualStyle();
        RefreshAllViews();

        if (_isScreenshotMode)
        {
            // Render the expanded notch nicely over a clean dark desktop header strip so PNG is crisp & non-blank
            RootBackdrop.Background = new LinearGradientBrush(
                WpfColor.FromRgb(15, 23, 42),
                WpfColor.FromRgb(9, 13, 24),
                90);
            _isPinned = true;
            SetExpanded(true);
            PositionWindowForScreenshot();
            Win32Helper.SendToBottomWithoutFocus(_hwnd);
            ShowHudPill("All Pro features unlocked · Free forever", "#34D399", keepForScreenshot: true);

            CompositionTarget.Rendering += OnScreenshotRenderingFrame;
            // Fallback timer ensures ~120 frames still advance if Windows throttles rendering while occluded behind windows
            _screenshotFallbackTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(16) };
            _screenshotFallbackTimer.Tick += (_, _) => AdvanceScreenshotFrame();
            _screenshotFallbackTimer.Start();
        }
        else
        {
            SetupTrayIcon();
            SetExpanded(false);
            PositionNotchOnSelectedDisplay();
        }

        StartTimers();
        _isInitializing = false;
    }

    private void OnScreenshotRenderingFrame(object? sender, EventArgs e)
    {
        AdvanceScreenshotFrame();
    }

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
        catch
        {
            // Exit cleanly even on IO failure
        }
        finally
        {
            System.Windows.Application.Current.Shutdown(0);
        }
    }

    private void PositionWindowForScreenshot()
    {
        Width = 740;
        Height = 390;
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
            if (_hwnd != IntPtr.Zero) Win32Helper.RemoveClipboardFormatListener(_hwnd);
            if (_trayIcon != null)
            {
                _trayIcon.Visible = false;
                _trayIcon.Dispose();
            }
        }
    }

    // ==================== SYSTEM TRAY ====================
    private void SetupTrayIcon()
    {
        _trayIcon = new Forms.NotifyIcon
        {
            Text = "NotchFlow — Free Dynamic Notch",
            Icon = System.Drawing.SystemIcons.Application,
            Visible = true
        };

        var menu = new Forms.ContextMenuStrip();
        menu.Items.Add("Expand / Collapse Notch", null, (_, _) => Dispatcher.Invoke(() =>
        {
            _isPinned = !_isExpanded;
            SetExpanded(!_isExpanded);
        }));
        menu.Items.Add("Smart Screen OCR Snip", null, (_, _) => Dispatcher.Invoke(LaunchSnipOcr));
        menu.Items.Add("Toggle Attached / Floating Pill", null, (_, _) => Dispatcher.Invoke(() =>
        {
            _state.Settings.NotchStyle = _state.Settings.NotchStyle == "Attached" ? "Floating" : "Attached";
            ApplyVisualStyle();
            StateStore.Save(_state);
        }));
        menu.Items.Add(new Forms.ToolStripSeparator());
        menu.Items.Add("Quit NotchFlow", null, (_, _) => Dispatcher.Invoke(Close));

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

    // ==================== WIN32 CLIPBOARD HOOK ====================
    private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (msg == Win32Helper.WM_CLIPBOARDUPDATE)
        {
            CaptureClipboardEntry();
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

                    // Keep pinned items + up to MaxClipboardItems (50 free!)
                    var pinned = _state.ClipboardHistory.Where(c => c.IsPinned).ToList();
                    var unpinned = _state.ClipboardHistory.Where(c => !c.IsPinned).Take(_state.Settings.MaxClipboardItems).ToList();
                    _state.ClipboardHistory = pinned.Concat(unpinned).OrderByDescending(c => c.IsPinned).ThenByDescending(c => c.CopiedAt).ToList();

                    RenderClipboardList();
                    ShowHudPill("Saved to Clipboard History", "#34D399");
                    StateStore.Save(_state);
                }
            }
        }
        catch
        {
            // Clipboard may be locked transiently by another app
        }
    }

    // ==================== TIMERS & LIVE UPDATES ====================
    private void StartTimers()
    {
        _clockTimer.Interval = TimeSpan.FromSeconds(1);
        _clockTimer.Tick += ClockTimer_Tick;
        _clockTimer.Start();

        _animTimer.Interval = TimeSpan.FromMilliseconds(160);
        _animTimer.Tick += (_, _) => AnimateFrame();
        _animTimer.Start();

        _mediaPollTimer.Interval = TimeSpan.FromSeconds(4);
        _mediaPollTimer.Tick += MediaPollTimer_Tick;
        _mediaPollTimer.Start();

        _collapseDelayTimer.Interval = TimeSpan.FromMilliseconds(360);
        _collapseDelayTimer.Tick += (_, _) =>
        {
            _collapseDelayTimer.Stop();
            if (!_isPinned && !IsMouseOver && !_isScreenshotMode)
                SetExpanded(false);
        };

        _hudDismissTimer.Interval = TimeSpan.FromSeconds(3.2);
        _hudDismissTimer.Tick += (_, _) =>
        {
            _hudDismissTimer.Stop();
            HudPillBorder.Visibility = Visibility.Collapsed;
            CompactStatusText.Visibility = Visibility.Visible;
        };
    }

    private void ClockTimer_Tick(object? sender, EventArgs e)
    {
        var now = DateTime.Now;
        CompactClockText.Text = now.ToString("HH:mm");
        TodayDateText.Text = $"{now:dddd, MMM d} · Quiet by design";
        TodayGreetingText.Text = now.Hour switch
        {
            < 12 => "Good morning",
            < 17 => "Good afternoon",
            _ => "Good evening"
        };

        // Pomodoro countdown
        if (_pomoRunning)
        {
            _pomoRemainingSec--;
            if (_pomoRemainingSec <= 0)
            {
                _pomoRunning = false;
                if (_pomoMode == "Work")
                {
                    _state.CompletedPomodorosToday++;
                    ShowHudPill("Focus session complete! Time for a break.", "#34D399");
                }
                else
                {
                    ShowHudPill("Break finished! Ready to focus.", "#38BDF8");
                }
                ResetPomodoroToCurrentMode();
                StateStore.Save(_state);
            }
            UpdatePomodoroDisplay();
        }

        // Synced lyrics gentle progression while playing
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
            ShowHudPill("Hydration check · Drink a glass of water", "#38BDF8");
        }

        // Prayer time countdown & alert
        UpdatePrayerDisplay(now);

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

        // Animate equalizer bars
        if (_isPlaying)
        {
            EqBar1.Height = 5 + _rng.Next(10);
            EqBar2.Height = 6 + _rng.Next(12);
            EqBar3.Height = 4 + _rng.Next(10);
            EqBar4.Height = 6 + _rng.Next(11);
        }
        else
        {
            EqBar1.Height = 4;
            EqBar2.Height = 4;
            EqBar3.Height = 4;
            EqBar4.Height = 4;
        }

        // Draw animated mascot
        DrawMascot(_animTick);

        // Animate status ring subtle color shift
        if (_state.Settings.StatusRingEnabled)
        {
            var ringColor = _pomoRunning
                ? WpfColor.FromArgb(140, 52, 211, 153)
                : _isPlaying
                    ? WpfColor.FromArgb(120, 56, 189, 248)
                    : WpfColor.FromArgb(70, 148, 163, 184);
            NotchOuterGlow.Background = new SolidColorBrush(ringColor);
        }
        else
        {
            NotchOuterGlow.Background = WpfBrushes.Transparent;
        }
    }

    private void MediaPollTimer_Tick(object? sender, EventArgs e)
    {
        if (!_isScreenshotMode)
        {
            var (vol, muted) = SystemAudioHelper.GetMasterVolume();
            _updatingVolumeSlider = true;
            VolumeSlider.Value = vol;
            VolumePercentText.Text = $"{vol}%";
            MuteBtn.Content = muted || vol == 0 ? "🔇" : vol < 40 ? "🔉" : "🔊";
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
    }

    // ==================== MASCOT VECTOR RENDERER ====================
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
        double bob = Math.Sin(tick * 0.45) * 1.1;

        if (type == "Cat")
        {
            // Little ears
            var leftEar = new Polygon
            {
                Points = new PointCollection { new(3, 8 + bob), new(6, 2 + bob), new(9, 7 + bob) },
                Fill = new SolidColorBrush(WpfColor.FromRgb(226, 232, 240))
            };
            var rightEar = new Polygon
            {
                Points = new PointCollection { new(13, 7 + bob), new(16, 2 + bob), new(19, 8 + bob) },
                Fill = new SolidColorBrush(WpfColor.FromRgb(226, 232, 240))
            };
            var head = new Ellipse
            {
                Width = 16, Height = 12,
                Fill = new SolidColorBrush(WpfColor.FromRgb(226, 232, 240))
            };
            Canvas.SetLeft(head, 3);
            Canvas.SetTop(head, 6 + bob);

            MascotCanvas.Children.Add(leftEar);
            MascotCanvas.Children.Add(rightEar);
            MascotCanvas.Children.Add(head);

            var eyeBrush = new SolidColorBrush(WpfColor.FromRgb(15, 23, 42));
            if (blink)
            {
                var lLine = new Line { X1 = 6.5, Y1 = 11.5 + bob, X2 = 9, Y2 = 11.5 + bob, Stroke = eyeBrush, StrokeThickness = 1.4 };
                var rLine = new Line { X1 = 13, Y1 = 11.5 + bob, X2 = 15.5, Y2 = 11.5 + bob, Stroke = eyeBrush, StrokeThickness = 1.4 };
                MascotCanvas.Children.Add(lLine);
                MascotCanvas.Children.Add(rLine);
            }
            else
            {
                var lEye = new Ellipse { Width = 2.5, Height = 2.8, Fill = eyeBrush };
                var rEye = new Ellipse { Width = 2.5, Height = 2.8, Fill = eyeBrush };
                Canvas.SetLeft(lEye, 6.8); Canvas.SetTop(lEye, 10 + bob);
                Canvas.SetLeft(rEye, 12.8); Canvas.SetTop(rEye, 10 + bob);
                MascotCanvas.Children.Add(lEye);
                MascotCanvas.Children.Add(rEye);
            }
        }
        else if (type == "Ghost")
        {
            var body = new Border
            {
                Width = 15, Height = 15,
                CornerRadius = new CornerRadius(8, 8, 3, 3),
                Background = new SolidColorBrush(WpfColor.FromRgb(125, 211, 252))
            };
            Canvas.SetLeft(body, 3.5);
            Canvas.SetTop(body, 2.5 + bob);
            MascotCanvas.Children.Add(body);

            var eyeBrush = new SolidColorBrush(WpfColor.FromRgb(7, 16, 25));
            var lEye = new Ellipse { Width = 2.6, Height = blink ? 1 : 3, Fill = eyeBrush };
            var rEye = new Ellipse { Width = 2.6, Height = blink ? 1 : 3, Fill = eyeBrush };
            Canvas.SetLeft(lEye, 7); Canvas.SetTop(lEye, 7.5 + bob);
            Canvas.SetLeft(rEye, 12.2); Canvas.SetTop(rEye, 7.5 + bob);
            MascotCanvas.Children.Add(lEye);
            MascotCanvas.Children.Add(rEye);
        }
        else // Orb
        {
            double r = 12 + Math.Sin(tick * 0.5) * 1.8;
            var orb = new Ellipse
            {
                Width = r, Height = r,
                Fill = new RadialGradientBrush(WpfColor.FromRgb(125, 211, 252), WpfColor.FromRgb(56, 189, 248))
            };
            Canvas.SetLeft(orb, (22 - r) / 2);
            Canvas.SetTop(orb, (20 - r) / 2);
            MascotCanvas.Children.Add(orb);
        }
    }

    // ==================== EXPAND / COLLAPSE & POSITIONING ====================
    private void SetExpanded(bool expand)
    {
        _isExpanded = expand;
        ExpandedPanel.Visibility = expand ? Visibility.Visible : Visibility.Collapsed;
        PinBtn.Content = _isPinned ? "📍" : "📌";
        PinBtn.ToolTip = _isPinned ? "Unpin (auto-collapse on hover out)" : "Pin notch open";

        if (!_isScreenshotMode)
        {
            PositionNotchOnSelectedDisplay();
        }
    }

    private void PositionNotchOnSelectedDisplay()
    {
        var screens = Forms.Screen.AllScreens;
        int idx = Math.Clamp(_state.Settings.SelectedDisplayIndex, 0, Math.Max(0, screens.Length - 1));
        var area = screens.Length > 0 ? screens[idx].Bounds : new System.Drawing.Rectangle(0, 0, 1920, 1080);

        double sizeScale = _state.Settings.NotchSize switch
        {
            "Small" => 0.90,
            "Large" => 1.12,
            _ => 1.0
        };

        double compactW = _state.Settings.NotchStyle == "Minimal" ? 260 : 370;
        double compactH = _state.Settings.NotchStyle == "Minimal" ? 32 : 40;

        CompactBar.Height = compactH;

        double targetW = _isExpanded ? Math.Round(690 * sizeScale) : Math.Round(compactW * sizeScale);
        double targetH = _isExpanded ? 356 : (compactH + 22);

        Width = targetW;
        Height = targetH;

        var dpi = VisualTreeHelper.GetDpi(this);
        double screenLeftDip = area.Left / dpi.DpiScaleX;
        double screenTopDip = area.Top / dpi.DpiScaleY;
        double screenWidthDip = area.Width / dpi.DpiScaleX;

        Left = screenLeftDip + (screenWidthDip - Width) / 2.0;
        Top = _state.Settings.NotchStyle == "Attached" ? screenTopDip : screenTopDip + 8;
    }

    private void ApplyVisualStyle()
    {
        var s = _state.Settings;
        bool isFloating = s.NotchStyle is "Floating" or "Minimal";

        NotchOuterGlow.CornerRadius = isFloating ? new CornerRadius(24) : new CornerRadius(0, 0, 26, 26);
        NotchOuterGlow.Padding = isFloating ? new Thickness(1.5) : new Thickness(1.5, 0, 1.5, 1.5);
        NotchSurface.CornerRadius = isFloating ? new CornerRadius(23) : new CornerRadius(0, 0, 25, 25);
        NotchSurface.BorderThickness = isFloating ? new Thickness(1) : new Thickness(1, 0, 1, 1);
        NotchOuterGlow.Margin = isFloating ? new Thickness(14, 6, 14, 16) : new Thickness(14, 0, 14, 16);

        NotchSurface.Background = s.ThemeStyle switch
        {
            "Obsidian" => new SolidColorBrush(WpfColor.FromArgb(250, 7, 9, 14)),
            "Midnight" => new SolidColorBrush(WpfColor.FromArgb(238, 12, 18, 36)),
            "WarmSlate" => new SolidColorBrush(WpfColor.FromArgb(240, 24, 24, 30)),
            _ => new SolidColorBrush(WpfColor.FromArgb(222, 11, 16, 26)) // FrostedGlass
        };

        NotchSurface.BorderBrush = s.ThemeStyle == "FrostedGlass"
            ? new SolidColorBrush(WpfColor.FromArgb(56, 255, 255, 255))
            : new SolidColorBrush(WpfColor.FromArgb(30, 255, 255, 255));

        if (!_isScreenshotMode)
            PositionNotchOnSelectedDisplay();
    }

    private void ShowHudPill(string message, string hexAccent = "#38BDF8", bool keepForScreenshot = false)
    {
        if (!_state.Settings.ShowHudPills && !keepForScreenshot) return;

        var color = (WpfColor)System.Windows.Media.ColorConverter.ConvertFromString(hexAccent);
        HudPillDot.Fill = new SolidColorBrush(color);
        HudPillBorder.Background = new SolidColorBrush(WpfColor.FromArgb(46, color.R, color.G, color.B));
        HudPillBorder.BorderBrush = new SolidColorBrush(WpfColor.FromArgb(120, color.R, color.G, color.B));
        HudPillText.Text = message;
        HudPillBorder.Visibility = Visibility.Visible;
        CompactStatusText.Visibility = Visibility.Collapsed;

        _hudDismissTimer.Stop();
        if (!keepForScreenshot)
            _hudDismissTimer.Start();
    }

    // ==================== INITIALIZATION & FULL REFRESH ====================
    private void InitControlsFromState()
    {
        // Populate Combos
        PrayerCityCombo.ItemsSource = UtilityServices.PrayerCities.Select(c => c.Name).ToList();
        PrayerCityCombo.SelectedItem = _state.Settings.PrayerCity;
        if (PrayerCityCombo.SelectedIndex < 0) PrayerCityCombo.SelectedIndex = 0;

        CurrencyFromCombo.ItemsSource = UtilityServices.SupportedCurrencies;
        CurrencyToCombo.ItemsSource = UtilityServices.SupportedCurrencies;
        CurrencyFromCombo.SelectedItem = "USD";
        CurrencyToCombo.SelectedItem = "IDR";

        TransFromCombo.ItemsSource = UtilityServices.Languages.Select(l => l.Name).ToList();
        TransToCombo.ItemsSource = UtilityServices.Languages.Select(l => l.Name).ToList();
        TransFromCombo.SelectedIndex = 0; // English
        TransToCombo.SelectedIndex = 1;   // Indonesian

        var screens = Forms.Screen.AllScreens;
        DisplayPickerCombo.ItemsSource = screens.Select((sc, idx) =>
            $"Display {idx + 1}{(sc.Primary ? " (Primary)" : "")} · {sc.Bounds.Width}×{sc.Bounds.Height}").ToList();
        DisplayPickerCombo.SelectedIndex = Math.Clamp(_state.Settings.SelectedDisplayIndex, 0, Math.Max(0, screens.Length - 1));

        // Settings checkboxes & inputs
        StatusRingCheck.IsChecked = _state.Settings.StatusRingEnabled;
        AutoHideFsCheck.IsChecked = _state.Settings.AutoHideFullscreen;
        HudPillsCheck.IsChecked = _state.Settings.ShowHudPills;
        WaterReminderCheck.IsChecked = _state.Settings.WaterReminderEnabled;
        WorkMinBox.Text = _state.Settings.PomodoroWorkMin.ToString();
        ShortMinBox.Text = _state.Settings.PomodoroShortMin.ToString();
        LongMinBox.Text = _state.Settings.PomodoroLongMin.ToString();
        IcsUrlBox.Text = _state.Settings.CalendarIcsUrl;
        QuickNoteBox.Text = _state.QuickNote;

        // Initial real volume read
        var (vol, muted) = SystemAudioHelper.GetMasterVolume();
        _updatingVolumeSlider = true;
        VolumeSlider.Value = vol;
        VolumePercentText.Text = $"{vol}%";
        MuteBtn.Content = muted ? "🔇" : "🔊";
        _updatingVolumeSlider = false;

        // Initial math & currency evaluation
        MathResultText.Text = UtilityServices.EvaluateMathOrUnit(MathInputBox.Text);
        UpdateCurrencyConversion();
        _ = RefreshCurrencyRatesBackgroundAsync();
    }

    private void RefreshAllViews()
    {
        UpdateMediaDisplay();
        UpdateLyricsDisplay();
        UpdatePomodoroDisplay();
        UpdateWaterDisplay();
        UpdatePrayerDisplay(DateTime.Now);
        RenderShelfList();
        RenderClipboardList();
        RenderTodoLists();
        RenderCalendarList();
    }

    // ==================== HOVER / PIN / DRAG EVENTS ====================
    private void Window_MouseEnter(object sender, System.Windows.Input.MouseEventArgs e)
    {
        _collapseDelayTimer.Stop();
        if (!_isExpanded && !_isScreenshotMode)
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
            _isPinned = !_isExpanded || !_isPinned;
            SetExpanded(!_isExpanded);
        }
    }

    private void PinBtn_Click(object sender, RoutedEventArgs e)
    {
        e.Handled = true;
        _isPinned = !_isPinned;
        if (_isPinned && !_isExpanded) SetExpanded(true);
        PinBtn.Content = _isPinned ? "📍" : "📌";
    }

    // ==================== NAVIGATION TABS ====================
    private void Tab_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not System.Windows.Controls.Button btn || btn.Tag is not string tag) return;
        SwitchMainTab(tag);
    }

    private void QuickOpenTranslate_Click(object sender, RoutedEventArgs e)
    {
        SwitchMainTab("Tools");
        ToolSubTab_Click(ToolTranslateBtn, new RoutedEventArgs());
    }

    private void SwitchMainTab(string tag)
    {
        var active = (Style)FindResource("NavTabBtnActive");
        var normal = (Style)FindResource("NavTabBtn");

        TabTodayBtn.Style = tag == "Today" ? active : normal;
        TabMediaBtn.Style = tag == "Media" ? active : normal;
        TabShelfBtn.Style = tag == "Shelf" ? active : normal;
        TabFocusBtn.Style = tag == "Focus" ? active : normal;
        TabToolsBtn.Style = tag == "Tools" ? active : normal;
        TabStyleBtn.Style = tag == "Style" ? active : normal;

        PanelToday.Visibility = tag == "Today" ? Visibility.Visible : Visibility.Collapsed;
        PanelMedia.Visibility = tag == "Media" ? Visibility.Visible : Visibility.Collapsed;
        PanelShelf.Visibility = tag == "Shelf" ? Visibility.Visible : Visibility.Collapsed;
        PanelFocus.Visibility = tag == "Focus" ? Visibility.Visible : Visibility.Collapsed;
        PanelTools.Visibility = tag == "Tools" ? Visibility.Visible : Visibility.Collapsed;
        PanelStyle.Visibility = tag == "Style" ? Visibility.Visible : Visibility.Collapsed;
    }

    private void FocusSubTab_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not System.Windows.Controls.Button btn || btn.Tag is not string tag) return;
        var active = (Style)FindResource("NavTabBtnActive");
        var normal = (Style)FindResource("NavTabBtn");

        SubTodoBtn.Style = tag == "Todo" ? active : normal;
        SubCalBtn.Style = tag == "Calendar" ? active : normal;
        SubPrayerBtn.Style = tag == "Prayer" ? active : normal;

        SubPanelTodo.Visibility = tag == "Todo" ? Visibility.Visible : Visibility.Collapsed;
        SubPanelCalendar.Visibility = tag == "Calendar" ? Visibility.Visible : Visibility.Collapsed;
        SubPanelPrayer.Visibility = tag == "Prayer" ? Visibility.Visible : Visibility.Collapsed;
    }

    private void ToolSubTab_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not System.Windows.Controls.Button btn || btn.Tag is not string tag) return;
        var active = (Style)FindResource("NavTabBtnActive");
        var normal = (Style)FindResource("NavTabBtn");

        ToolMathBtn.Style = tag == "Math" ? active : normal;
        ToolCurrencyBtn.Style = tag == "Currency" ? active : normal;
        ToolTranslateBtn.Style = tag == "Translate" ? active : normal;
        ToolOcrBtn.Style = tag == "Ocr" ? active : normal;
        ToolNoteBtn.Style = tag == "Note" ? active : normal;

        ToolPanelMath.Visibility = tag == "Math" ? Visibility.Visible : Visibility.Collapsed;
        ToolPanelCurrency.Visibility = tag == "Currency" ? Visibility.Visible : Visibility.Collapsed;
        ToolPanelTranslate.Visibility = tag == "Translate" ? Visibility.Visible : Visibility.Collapsed;
        ToolPanelOcr.Visibility = tag == "Ocr" ? Visibility.Visible : Visibility.Collapsed;
        ToolPanelNote.Visibility = tag == "Note" ? Visibility.Visible : Visibility.Collapsed;
    }

    // ==================== MEDIA & SYNCED LYRICS ====================
    private void UpdateMediaDisplay()
    {
        CompactStatusText.Text = $"{_currentTitle} · {_currentArtist}";
        TodayTrackTitle.Text = _currentTitle;
        TodayTrackArtist.Text = _currentArtist;
        MediaTrackTitle.Text = _currentTitle;
        MediaTrackArtist.Text = _currentArtist;
        MediaSourceBadge.Text = _currentSource.ToUpperInvariant();

        string icon = _isPlaying ? "❚❚" : "▶";
        TodayPlayBtn.Content = icon;
        MediaPlayBtn.Content = icon;
    }

    private void UpdateLyricsDisplay()
    {
        if (_lyrics.Count == 0) return;
        int cur = Math.Clamp(_lyricIndex, 0, _lyrics.Count - 1);
        LyricPrevText.Text = cur > 0 ? _lyrics[cur - 1].Text : "";
        LyricActiveText.Text = _lyrics[cur].Text;
        LyricNext1Text.Text = cur + 1 < _lyrics.Count ? _lyrics[cur + 1].Text : "";
        LyricNext2Text.Text = cur + 2 < _lyrics.Count ? _lyrics[cur + 2].Text : "";
    }

    private void MediaPlayPause_Click(object sender, RoutedEventArgs e)
    {
        _isPlaying = !_isPlaying;
        Win32Helper.SendMediaPlayPause();
        UpdateMediaDisplay();
        ShowHudPill(_isPlaying ? "Playing media" : "Paused media", "#38BDF8");
    }

    private void MediaNext_Click(object sender, RoutedEventArgs e)
    {
        Win32Helper.SendMediaNext();
        _lyricIndex = 0;
        ShowHudPill("Next track", "#38BDF8");
    }

    private void MediaPrev_Click(object sender, RoutedEventArgs e)
    {
        Win32Helper.SendMediaPrev();
        _lyricIndex = 0;
        ShowHudPill("Previous track", "#38BDF8");
    }

    private void VolumeSlider_ValueChanged(object sender, RoutedPropertyChangedEventArgs<double> e)
    {
        if (_updatingVolumeSlider || _isInitializing) return;
        int v = (int)Math.Round(e.NewValue);
        VolumePercentText.Text = $"{v}%";
        SystemAudioHelper.SetMasterVolume(v);
        MuteBtn.Content = v == 0 ? "🔇" : v < 40 ? "🔉" : "🔊";
        ShowHudPill($"Volume {v}%", "#38BDF8");
    }

    private void VolumeMute_Click(object sender, RoutedEventArgs e)
    {
        SystemAudioHelper.ToggleMute();
        var (vol, muted) = SystemAudioHelper.GetMasterVolume();
        MuteBtn.Content = muted ? "🔇" : "🔊";
        ShowHudPill(muted ? "Audio muted" : $"Volume {vol}%", "#38BDF8");
    }

    private async void RefreshLyrics_Click(object sender, RoutedEventArgs e)
    {
        var session = Win32Helper.DetectActiveMediaSession();
        if (session.Found)
        {
            _currentTitle = session.Title;
            _currentArtist = session.Artist;
            _currentSource = session.Source;
            UpdateMediaDisplay();
        }
        await FetchLyricsForCurrentTrackAsync();
        ShowHudPill("Synced lyrics refreshed", "#34D399");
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

    private void LyricPrev_Click(object sender, RoutedEventArgs e)
    {
        if (_lyrics.Count == 0) return;
        _lyricIndex = (_lyricIndex - 1 + _lyrics.Count) % _lyrics.Count;
        UpdateLyricsDisplay();
    }

    private void LyricNext_Click(object sender, RoutedEventArgs e)
    {
        if (_lyrics.Count == 0) return;
        _lyricIndex = (_lyricIndex + 1) % _lyrics.Count;
        UpdateLyricsDisplay();
    }

    // ==================== FILE SHELF (DRAG IN & DRAG OUT) ====================
    private void Window_DragEnter(object sender, System.Windows.DragEventArgs e)
    {
        if (e.Data.GetDataPresent(System.Windows.DataFormats.FileDrop))
        {
            e.Effects = System.Windows.DragDropEffects.Copy;
            if (!_isExpanded) SetExpanded(true);
            SwitchMainTab("Shelf");
        }
    }

    private void Window_Drop(object sender, System.Windows.DragEventArgs e)
    {
        if (e.Data.GetDataPresent(System.Windows.DataFormats.FileDrop))
        {
            var files = (string[]?)e.Data.GetData(System.Windows.DataFormats.FileDrop);
            if (files != null && files.Length > 0)
            {
                AddFilesToShelf(files);
            }
        }
    }

    private void AddFilesToShelf(IEnumerable<string> paths)
    {
        int added = 0;
        foreach (var path in paths)
        {
            if (string.IsNullOrWhiteSpace(path)) continue;
            if (_state.Shelf.Any(s => s.FullPath.Equals(path, StringComparison.OrdinalIgnoreCase))) continue;

            long size = 0;
            if (File.Exists(path)) size = new FileInfo(path).Length;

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
            ShowHudPill($"Pinned {added} file(s) to Shelf", "#38BDF8");
        }
    }

    private void ShelfAddFile_Click(object sender, RoutedEventArgs e)
    {
        var dlg = new Microsoft.Win32.OpenFileDialog { Multiselect = true, Title = "Add files to NotchFlow Shelf" };
        if (dlg.ShowDialog() == true)
            AddFilesToShelf(dlg.FileNames);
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
                Background = new SolidColorBrush(WpfColor.FromArgb(26, 255, 255, 255)),
                BorderBrush = new SolidColorBrush(WpfColor.FromArgb(35, 255, 255, 255)),
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(8, 6, 8, 6),
                Margin = new Thickness(0, 0, 0, 6),
                Cursor = System.Windows.Input.Cursors.Hand,
                Tag = item,
                ToolTip = "Drag out to drop into any app · Double-click to open"
            };

            card.PreviewMouseLeftButtonDown += (s, ev) =>
            {
                _shelfDragStart = ev.GetPosition(null);
                if (ev.ClickCount == 2 && File.Exists(item.FullPath))
                {
                    try { Process.Start(new ProcessStartInfo(item.FullPath) { UseShellExecute = true }); } catch { }
                }
            };

            card.MouseMove += (s, ev) =>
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
                Background = new SolidColorBrush(WpfColor.FromArgb(48, 56, 189, 248)),
                CornerRadius = new CornerRadius(6),
                Padding = new Thickness(6, 2, 6, 2),
                Margin = new Thickness(0, 0, 8, 0),
                VerticalAlignment = VerticalAlignment.Center,
                Child = new TextBlock { Text = item.ExtensionBadge, Foreground = new SolidColorBrush(WpfColor.FromRgb(125, 211, 252)), FontSize = 9.5, FontWeight = FontWeights.Bold }
            };
            Grid.SetColumn(badge, 0);

            var info = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            info.Children.Add(new TextBlock { Text = item.FileName, Foreground = WpfBrushes.White, FontSize = 11.5, FontWeight = FontWeights.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis });
            info.Children.Add(new TextBlock { Text = $"{item.SizeLabel} · Drag out anywhere", Foreground = new SolidColorBrush(WpfColor.FromRgb(148, 163, 184)), FontSize = 10 });
            Grid.SetColumn(info, 1);

            var removeBtn = new System.Windows.Controls.Button
            {
                Content = "✕",
                Style = (Style)FindResource("CircleIconBtn"),
                Width = 22, Height = 22, FontSize = 10
            };
            removeBtn.Click += (_, _) =>
            {
                _state.Shelf.Remove(item);
                RenderShelfList();
                StateStore.Save(_state);
            };
            Grid.SetColumn(removeBtn, 2);

            row.Children.Add(badge);
            row.Children.Add(info);
            row.Children.Add(removeBtn);
            card.Child = row;
            ShelfItemsPanel.Children.Add(card);
        }
    }

    // ==================== CLIPBOARD HISTORY ====================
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

        ClipHeaderText.Text = $"CLIPBOARD HISTORY ({_state.ClipboardHistory.Count}/{_state.Settings.MaxClipboardItems})";

        foreach (var entry in items)
        {
            var card = new Border
            {
                Background = entry.IsPinned
                    ? new SolidColorBrush(WpfColor.FromArgb(32, 52, 211, 153))
                    : new SolidColorBrush(WpfColor.FromArgb(22, 255, 255, 255)),
                BorderBrush = new SolidColorBrush(WpfColor.FromArgb(30, 255, 255, 255)),
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(9),
                Padding = new Thickness(8, 5, 6, 5),
                Margin = new Thickness(0, 0, 0, 5)
            };

            var row = new Grid();
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var textStack = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Cursor = System.Windows.Input.Cursors.Hand };
            textStack.Children.Add(new TextBlock { Text = entry.Preview, Foreground = WpfBrushes.White, FontSize = 11.5, TextTrimming = TextTrimming.CharacterEllipsis });
            textStack.Children.Add(new TextBlock { Text = entry.IsPinned ? $"Pinned · {entry.TimeLabel}" : entry.TimeLabel, Foreground = new SolidColorBrush(WpfColor.FromRgb(148, 163, 184)), FontSize = 9.5 });
            textStack.MouseLeftButtonDown += (_, _) =>
            {
                try { System.Windows.Clipboard.SetText(entry.Text); } catch { }
                ShowHudPill("Copied from history", "#34D399");
            };
            Grid.SetColumn(textStack, 0);

            var actions = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            var pinBtn = new System.Windows.Controls.Button
            {
                Content = entry.IsPinned ? "★" : "☆",
                Style = (Style)FindResource("CircleIconBtn"),
                Width = 22, Height = 22, FontSize = 11, Margin = new Thickness(4, 0, 3, 0)
            };
            pinBtn.Click += (_, _) =>
            {
                entry.IsPinned = !entry.IsPinned;
                RenderClipboardList();
                StateStore.Save(_state);
            };

            var delBtn = new System.Windows.Controls.Button
            {
                Content = "✕",
                Style = (Style)FindResource("CircleIconBtn"),
                Width = 22, Height = 22, FontSize = 10
            };
            delBtn.Click += (_, _) =>
            {
                _state.ClipboardHistory.Remove(entry);
                RenderClipboardList();
                StateStore.Save(_state);
            };

            actions.Children.Add(pinBtn);
            actions.Children.Add(delBtn);
            Grid.SetColumn(actions, 1);

            row.Children.Add(textStack);
            row.Children.Add(actions);
            card.Child = row;
            ClipboardItemsPanel.Children.Add(card);
        }
    }

    // ==================== POMODORO & WATER ====================
    private void UpdatePomodoroDisplay()
    {
        var ts = TimeSpan.FromSeconds(Math.Max(0, _pomoRemainingSec));
        var formatted = $"{(int)ts.TotalMinutes:00}:{ts.Seconds:00}";
        PomoBigTimerText.Text = formatted;
        TodayPomoTime.Text = formatted;
        CompactTimerText.Text = formatted;
        PomoStartBtn.Content = _pomoRunning ? "Pause" : "Start";
        TodayPomoBtn.Content = _pomoRunning ? "Pause" : "Start Focus";
        PomoSessionsText.Text = $"· {_state.CompletedPomodorosToday} done";
    }

    private void ResetPomodoroToCurrentMode()
    {
        int mins = _pomoMode switch
        {
            "Short" => _state.Settings.PomodoroShortMin,
            "Long" => _state.Settings.PomodoroLongMin,
            _ => _state.Settings.PomodoroWorkMin
        };
        _pomoRemainingSec = Math.Max(1, mins) * 60;
        UpdatePomodoroDisplay();
    }

    private void PomoMode_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not System.Windows.Controls.Button btn || btn.Tag is not string mode) return;
        _pomoMode = mode;
        _pomoRunning = false;

        var active = (Style)FindResource("NavTabBtnActive");
        var normal = (Style)FindResource("NavTabBtn");
        PomoModeWorkBtn.Style = mode == "Work" ? active : normal;
        PomoModeShortBtn.Style = mode == "Short" ? active : normal;
        PomoModeLongBtn.Style = mode == "Long" ? active : normal;

        ResetPomodoroToCurrentMode();
    }

    private void PomodoroToggle_Click(object sender, RoutedEventArgs e)
    {
        _pomoRunning = !_pomoRunning;
        UpdatePomodoroDisplay();
        ShowHudPill(_pomoRunning ? $"Pomodoro {_pomoMode} started" : "Pomodoro paused", "#34D399");
    }

    private void PomodoroReset_Click(object sender, RoutedEventArgs e)
    {
        _pomoRunning = false;
        ResetPomodoroToCurrentMode();
    }

    private void PomoApplyCustom_Click(object sender, RoutedEventArgs e)
    {
        if (int.TryParse(WorkMinBox.Text, out var w)) _state.Settings.PomodoroWorkMin = Math.Clamp(w, 1, 180);
        if (int.TryParse(ShortMinBox.Text, out var s)) _state.Settings.PomodoroShortMin = Math.Clamp(s, 1, 60);
        if (int.TryParse(LongMinBox.Text, out var l)) _state.Settings.PomodoroLongMin = Math.Clamp(l, 1, 90);
        _pomoRunning = false;
        ResetPomodoroToCurrentMode();
        StateStore.Save(_state);
        ShowHudPill("Custom Pomodoro durations saved", "#34D399");
    }

    private void UpdateWaterDisplay()
    {
        int count = _state.Settings.WaterCountToday;
        int goal = Math.Max(1, _state.Settings.WaterGoal);
        TodayWaterText.Text = $"{count} / {goal}";
        WaterDetailText.Text = $"Water Intake: {count} / {goal} glasses";
        double ratio = Math.Clamp(count / (double)goal, 0, 1);
        WaterBarFill.Width = Math.Round(240 * ratio);
    }

    private void WaterAdd_Click(object sender, RoutedEventArgs e)
    {
        _state.Settings.WaterCountToday++;
        UpdateWaterDisplay();
        StateStore.Save(_state);
        ShowHudPill($"Hydration: {_state.Settings.WaterCountToday}/{_state.Settings.WaterGoal} glasses", "#38BDF8");
    }

    private void WaterSub_Click(object sender, RoutedEventArgs e)
    {
        _state.Settings.WaterCountToday = Math.Max(0, _state.Settings.WaterCountToday - 1);
        UpdateWaterDisplay();
        StateStore.Save(_state);
    }

    private void WaterReminder_Changed(object sender, RoutedEventArgs e)
    {
        if (_isInitializing) return;
        _state.Settings.WaterReminderEnabled = WaterReminderCheck.IsChecked == true;
        StateStore.Save(_state);
    }

    // ==================== TO-DO, CALENDAR & PRAYER TIMES ====================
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
        StateStore.Save(_state);
    }

    private void RenderTodoLists()
    {
        TodoListPanel.Children.Clear();
        TodayTasksList.Children.Clear();

        foreach (var item in _state.Todos)
        {
            // Full list item
            var row = new Border
            {
                Background = new SolidColorBrush(WpfColor.FromArgb(20, 255, 255, 255)),
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(8, 5, 6, 5),
                Margin = new Thickness(0, 0, 0, 5)
            };

            var grid = new Grid();
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var cb = new System.Windows.Controls.CheckBox
            {
                IsChecked = item.IsDone,
                Content = item.Title,
                Foreground = item.IsDone ? new SolidColorBrush(WpfColor.FromRgb(100, 116, 139)) : WpfBrushes.White,
                FontSize = 11.5,
                VerticalContentAlignment = VerticalAlignment.Center
            };
            cb.Checked += (_, _) => { item.IsDone = true; RenderTodoLists(); StateStore.Save(_state); };
            cb.Unchecked += (_, _) => { item.IsDone = false; RenderTodoLists(); StateStore.Save(_state); };
            Grid.SetColumn(cb, 0);

            var del = new System.Windows.Controls.Button
            {
                Content = "✕",
                Style = (Style)FindResource("CircleIconBtn"),
                Width = 20, Height = 20, FontSize = 9.5
            };
            del.Click += (_, _) => { _state.Todos.Remove(item); RenderTodoLists(); StateStore.Save(_state); };
            Grid.SetColumn(del, 1);

            grid.Children.Add(cb);
            grid.Children.Add(del);
            row.Child = grid;
            TodoListPanel.Children.Add(row);
        }

        // Compact preview on Today tab
        foreach (var item in _state.Todos.Take(4))
        {
            var cb = new System.Windows.Controls.CheckBox
            {
                IsChecked = item.IsDone,
                Content = item.Title,
                Foreground = item.IsDone ? new SolidColorBrush(WpfColor.FromRgb(100, 116, 139)) : new SolidColorBrush(WpfColor.FromRgb(226, 232, 240)),
                FontSize = 11.5,
                Margin = new Thickness(0, 0, 0, 6)
            };
            cb.Checked += (_, _) => { item.IsDone = true; RenderTodoLists(); StateStore.Save(_state); };
            cb.Unchecked += (_, _) => { item.IsDone = false; RenderTodoLists(); StateStore.Save(_state); };
            TodayTasksList.Children.Add(cb);
        }
    }

    private async void SyncCalendar_Click(object sender, RoutedEventArgs e)
    {
        var url = IcsUrlBox.Text.Trim();
        _state.Settings.CalendarIcsUrl = url;
        StateStore.Save(_state);
        if (string.IsNullOrEmpty(url))
        {
            ShowHudPill("Paste a Google Calendar .ics URL first", "#FBBF24");
            return;
        }
        var synced = await UtilityServices.FetchIcsEventsAsync(url);
        if (synced.Count > 0)
        {
            _state.Events.RemoveAll(ev => ev.Source == "Calendar");
            _state.Events.AddRange(synced);
            _state.Events = _state.Events.OrderBy(ev => ev.Start).ToList();
            RenderCalendarList();
            StateStore.Save(_state);
            ShowHudPill($"Synced {synced.Count} calendar events", "#34D399");
        }
        else
        {
            ShowHudPill("No upcoming events found at URL", "#FBBF24");
        }
    }

    private void AddLocalEvent_Click(object sender, RoutedEventArgs e)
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
        TodayNextEventText.Text = nextEv != null ? $"Next: {nextEv.Title} ({nextEv.Start:HH:mm})" : "No upcoming events";

        foreach (var ev in ordered)
        {
            var card = new Border
            {
                Background = new SolidColorBrush(WpfColor.FromArgb(20, 255, 255, 255)),
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(8, 6, 8, 6),
                Margin = new Thickness(0, 0, 0, 5)
            };
            var row = new Grid();
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var stack = new StackPanel();
            stack.Children.Add(new TextBlock { Text = ev.Title, Foreground = WpfBrushes.White, FontSize = 11.5, FontWeight = FontWeights.SemiBold });
            stack.Children.Add(new TextBlock { Text = $"{ev.Start:ddd HH:mm} - {ev.End:HH:mm} · {ev.Source}", Foreground = new SolidColorBrush(WpfColor.FromRgb(148, 163, 184)), FontSize = 10 });
            Grid.SetColumn(stack, 0);

            var del = new System.Windows.Controls.Button { Content = "✕", Style = (Style)FindResource("CircleIconBtn"), Width = 20, Height = 20, FontSize = 9.5 };
            del.Click += (_, _) => { _state.Events.Remove(ev); RenderCalendarList(); StateStore.Save(_state); };
            Grid.SetColumn(del, 1);

            row.Children.Add(stack);
            row.Children.Add(del);
            card.Child = row;
            CalendarEventsPanel.Children.Add(card);
        }
    }

    private void PrayerCityCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_isInitializing || PrayerCityCombo.SelectedItem is not string cityName) return;
        var preset = UtilityServices.PrayerCities.FirstOrDefault(c => c.Name == cityName);
        if (preset != null)
        {
            _state.Settings.PrayerCity = preset.Name;
            _state.Settings.PrayerLat = preset.Lat;
            _state.Settings.PrayerLon = preset.Lon;
            _state.Settings.PrayerMethod = preset.Method;
            UpdatePrayerDisplay(DateTime.Now);
            StateStore.Save(_state);
        }
    }

    private void UpdatePrayerDisplay(DateTime now)
    {
        var s = _state.Settings;
        var schedule = UtilityServices.ComputePrayerTimes(now, s.PrayerLat, s.PrayerLon, s.PrayerMethod);
        var (next, rem) = UtilityServices.GetNextPrayer(schedule, now);

        TodayPrayerHeader.Text = $"NEXT PRAYER · {s.PrayerCity.ToUpperInvariant()}";
        TodayPrayerName.Text = $"{next.Name} · {next.Time:hh\\:mm}";
        TodayPrayerCountdown.Text = $"in {(int)rem.TotalHours}h {rem.Minutes:00}m";

        // Sun day progress bar (05:00 to 19:00)
        double progress = Math.Clamp((now.TimeOfDay.TotalHours - 5.0) / 14.0, 0.06, 1.0);
        SunProgressFill.Width = Math.Round(290 * progress);

        // Gentle prayer alert when within 1 minute
        var key = $"{now:yyyyMMdd}-{next.Name}";
        if (!_isScreenshotMode && rem.TotalMinutes <= 1 && _lastNotifiedPrayer != key)
        {
            _lastNotifiedPrayer = key;
            ShowHudPill($"Prayer Time: {next.Name} ({s.PrayerCity})", "#FBBF24");
        }

        // Render full 6-row schedule in Focus > Prayer Times
        PrayerSchedulePanel.Children.Clear();
        foreach (var rowItem in schedule)
        {
            bool isNext = rowItem.Name == next.Name;
            var card = new Border
            {
                Background = isNext
                    ? new SolidColorBrush(WpfColor.FromArgb(44, 56, 189, 248))
                    : new SolidColorBrush(WpfColor.FromArgb(18, 255, 255, 255)),
                BorderBrush = isNext
                    ? new SolidColorBrush(WpfColor.FromArgb(100, 56, 189, 248))
                    : WpfBrushes.Transparent,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(9, 5, 9, 5),
                Margin = new Thickness(0, 0, 0, 4)
            };

            var g = new Grid();
            g.Children.Add(new TextBlock
            {
                Text = isNext ? $"{rowItem.Name}  (Next)" : rowItem.Name,
                Foreground = isNext ? WpfBrushes.White : new SolidColorBrush(WpfColor.FromRgb(203, 213, 225)),
                FontWeight = isNext ? FontWeights.Bold : FontWeights.Normal,
                FontSize = 11.5
            });
            g.Children.Add(new TextBlock
            {
                Text = $"{rowItem.Time:hh\\:mm}",
                HorizontalAlignment = System.Windows.HorizontalAlignment.Right,
                Foreground = isNext ? new SolidColorBrush(WpfColor.FromRgb(125, 211, 252)) : WpfBrushes.White,
                FontWeight = FontWeights.SemiBold,
                FontSize = 12
            });

            card.Child = g;
            PrayerSchedulePanel.Children.Add(card);
        }
    }

    // ==================== QUICK TOOLS: MATH, CURRENCY, TRANSLATE, OCR, NOTES ====================
    private void MathInputBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (MathResultText == null) return;
        MathResultText.Text = UtilityServices.EvaluateMathOrUnit(MathInputBox.Text);
    }

    private void MathPreset_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Content is string expr)
            MathInputBox.Text = expr;
    }

    private void CopyMathResult_Click(object sender, RoutedEventArgs e)
    {
        try { System.Windows.Clipboard.SetText(MathResultText.Text); } catch { }
        ShowHudPill($"Copied: {MathResultText.Text}", "#34D399");
    }

    private async Task RefreshCurrencyRatesBackgroundAsync()
    {
        bool live = await UtilityServices.RefreshCurrencyRatesAsync();
        Dispatcher.Invoke(() =>
        {
            CurrencyRateStatus.Text = live
                ? "CURRENCY CONVERTER · LIVE RATES ACTIVE"
                : "CURRENCY CONVERTER · OFFLINE FALLBACK RATES";
            UpdateCurrencyConversion();
        });
    }

    private async void RefreshRates_Click(object sender, RoutedEventArgs e)
    {
        await RefreshCurrencyRatesBackgroundAsync();
        ShowHudPill(UtilityServices.UsingLiveRates ? "Live currency rates updated" : "Using offline currency rates", "#34D399");
    }

    private void CurrencyChanged(object sender, EventArgs e)
    {
        if (!_isInitializing) UpdateCurrencyConversion();
    }

    private void CurrencySwap_Click(object sender, RoutedEventArgs e)
    {
        (CurrencyFromCombo.SelectedItem, CurrencyToCombo.SelectedItem) = (CurrencyToCombo.SelectedItem, CurrencyFromCombo.SelectedItem);
        UpdateCurrencyConversion();
    }

    private void UpdateCurrencyConversion()
    {
        if (CurrencyAmountBox == null || CurrencyFromCombo?.SelectedItem is not string from || CurrencyToCombo?.SelectedItem is not string to)
            return;

        if (double.TryParse(CurrencyAmountBox.Text.Replace(",", ""), NumberStyles.Any, CultureInfo.InvariantCulture, out var amt))
        {
            double converted = UtilityServices.ConvertCurrency(amt, from, to);
            CurrencyResultText.Text = converted >= 100
                ? $"{converted:N2} {to}"
                : $"{converted:0.####} {to}";
        }
        else
        {
            CurrencyResultText.Text = "Enter a valid amount";
        }
    }

    private void CopyCurrencyResult_Click(object sender, RoutedEventArgs e)
    {
        try { System.Windows.Clipboard.SetText(CurrencyResultText.Text); } catch { }
        ShowHudPill($"Copied: {CurrencyResultText.Text}", "#34D399");
    }

    private async void Translate_Click(object sender, RoutedEventArgs e)
    {
        int fi = Math.Clamp(TransFromCombo.SelectedIndex, 0, UtilityServices.Languages.Length - 1);
        int ti = Math.Clamp(TransToCombo.SelectedIndex, 0, UtilityServices.Languages.Length - 1);
        TransOutputBox.Text = "Translating…";
        TransOutputBox.Text = await UtilityServices.TranslateAsync(
            TransInputBox.Text,
            UtilityServices.Languages[fi].Code,
            UtilityServices.Languages[ti].Code);
    }

    private void CopyTranslation_Click(object sender, RoutedEventArgs e)
    {
        try { System.Windows.Clipboard.SetText(TransOutputBox.Text); } catch { }
        ShowHudPill("Translation copied", "#34D399");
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
        SwitchMainTab("Tools");
        ToolSubTab_Click(ToolOcrBtn, new RoutedEventArgs());

        if (ok == true && !string.IsNullOrEmpty(overlay.CapturedImagePath))
        {
            AddFilesToShelf([overlay.CapturedImagePath]);
            OcrOutputBox.Text = "Running Windows Smart OCR…";
            var text = await UtilityServices.RunWindowsOcrAsync(overlay.CapturedImagePath);
            OcrOutputBox.Text = text;
            try { System.Windows.Clipboard.SetText(text); } catch { }
            ShowHudPill("OCR complete & snip added to Shelf", "#34D399");
        }
    }

    private void CopyOcrText_Click(object sender, RoutedEventArgs e)
    {
        try { System.Windows.Clipboard.SetText(OcrOutputBox.Text); } catch { }
        ShowHudPill("OCR text copied", "#34D399");
    }

    private void QuickNoteBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (_isInitializing) return;
        _state.QuickNote = QuickNoteBox.Text;
    }

    private void CopyNote_Click(object sender, RoutedEventArgs e)
    {
        try { System.Windows.Clipboard.SetText(QuickNoteBox.Text); } catch { }
        ShowHudPill("Quick note copied", "#FBBF24");
    }

    private void ClearNote_Click(object sender, RoutedEventArgs e)
    {
        QuickNoteBox.Text = "";
        _state.QuickNote = "";
        StateStore.Save(_state);
    }

    // ==================== STYLE & SETTINGS (ALL PRO FEATURES FREE) ====================
    private void SetShape_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string shape)
        {
            _state.Settings.NotchStyle = shape;
            ApplyVisualStyle();
            StateStore.Save(_state);
            ShowHudPill($"Style: {shape}", "#38BDF8");
        }
    }

    private void SetSize_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string size)
        {
            _state.Settings.NotchSize = size;
            ApplyVisualStyle();
            StateStore.Save(_state);
            ShowHudPill($"Size: {size}", "#38BDF8");
        }
    }

    private void SetTheme_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string theme)
        {
            _state.Settings.ThemeStyle = theme;
            ApplyVisualStyle();
            StateStore.Save(_state);
            ShowHudPill($"Theme: {theme}", "#38BDF8");
        }
    }

    private void SetMascot_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string mascot)
        {
            _state.Settings.MascotType = mascot;
            DrawMascot(_animTick);
            StateStore.Save(_state);
            ShowHudPill($"Mascot: {mascot}", "#34D399");
        }
    }

    private void DisplayPickerCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_isInitializing || DisplayPickerCombo.SelectedIndex < 0) return;
        _state.Settings.SelectedDisplayIndex = DisplayPickerCombo.SelectedIndex;
        if (!_isScreenshotMode) PositionNotchOnSelectedDisplay();
        StateStore.Save(_state);
    }

    private void BehaviorCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (_isInitializing) return;
        _state.Settings.StatusRingEnabled = StatusRingCheck.IsChecked == true;
        _state.Settings.AutoHideFullscreen = AutoHideFsCheck.IsChecked == true;
        _state.Settings.ShowHudPills = HudPillsCheck.IsChecked == true;
        StateStore.Save(_state);
    }

    private void TestMessagePill_Click(object sender, RoutedEventArgs e)
    {
        ShowHudPill("Message Pill · New alert arrived cleanly!", "#38BDF8");
    }

    private void QuitApp_Click(object sender, RoutedEventArgs e) => Close();
}
