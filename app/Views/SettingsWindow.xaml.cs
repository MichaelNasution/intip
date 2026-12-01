using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using NotchFlow.Models;
using NotchFlow.Services;
using Forms = System.Windows.Forms;
using WpfBrushes = System.Windows.Media.Brushes;
using WpfColor = System.Windows.Media.Color;

namespace NotchFlow.Views;

public partial class SettingsWindow : Window
{
    private readonly AppState _state;
    private readonly Action _onSettingsChanged;
    private readonly Func<Task> _onSyncCalendar;
    private readonly Action _onTestHud;
    private readonly Action _onLaunchOcr;
    private readonly Action _onQuitApp;
    private bool _loading = true;

    private static readonly string[] WidgetChoices =
        ["Weather", "Focus today", "Next prayer", "This week", "World clock", "Moon", "Countdown"];

    public SettingsWindow(
        AppState state,
        Action onSettingsChanged,
        Func<Task> onSyncCalendar,
        Action onTestHud,
        Action onLaunchOcr,
        Action onQuitApp)
    {
        InitializeComponent();
        _state = state;
        _onSettingsChanged = onSettingsChanged;
        _onSyncCalendar = onSyncCalendar;
        _onTestHud = onTestHud;
        _onLaunchOcr = onLaunchOcr;
        _onQuitApp = onQuitApp;

        PopulateOptions();
        LoadFromState();
        _loading = false;
    }

    private void PopulateOptions()
    {
        StatusRingCombo.ItemsSource = new[] { "No ring", "Today's water", "Tasks done today", "Battery on laptops" };
        MascotCombo.ItemsSource = new[] { "None", "Cat", "Ghost", "Orb" };

        var screens = Forms.Screen.AllScreens;
        DisplayCombo.ItemsSource = screens.Select((sc, idx) =>
            $"Display {idx + 1}{(sc.Primary ? " (Primary)" : "")} · {sc.Bounds.Width}×{sc.Bounds.Height}").ToList();

        LyricsOffsetCombo.ItemsSource = new[] { "Off", "0.3 s", "0.6 s", "1 s" };

        LeftWidgetCombo.ItemsSource = WidgetChoices;
        RightWidgetCombo.ItemsSource = WidgetChoices;

        var worldCities = UtilityServices.WorldClockCities.Select(c => c.City).ToList();
        WorldCity1Combo.ItemsSource = worldCities;
        WorldCity2Combo.ItemsSource = worldCities;

        WaterCupCombo.ItemsSource = new[] { "200 ml", "250 ml", "350 ml", "500 ml" };
        WaterIntervalCombo.ItemsSource = new[] { "30 min", "45 min", "60 min", "90 min" };

        PrayerCityCombo.ItemsSource = UtilityServices.PrayerCities.Select(c => c.Name).ToList();
        PrayerMethodCombo.ItemsSource = UtilityServices.PrayerMethods;

        ClipLimitCombo.ItemsSource = new[] { "5 items", "15 items", "30 items", "50 items" };
    }

    private void LoadFromState()
    {
        var s = _state.Settings;
        s.EnsureValidPages();

        // General
        MinimalNotchCheck.IsChecked = s.MinimalNotch;
        ShowDateTimeCheck.IsChecked = s.ShowDateTime;
        AutoHideFsCheck.IsChecked = s.AutoHideFullscreen;
        ReminderSoundsCheck.IsChecked = s.ReminderSounds;

        StatusRingCombo.SelectedIndex = s.StatusRingMode switch
        {
            "None" => 0,
            "Tasks" => 2,
            "Battery" => 3,
            _ => 1
        };
        MascotCombo.SelectedItem = s.MascotType;
        if (MascotCombo.SelectedIndex < 0) MascotCombo.SelectedIndex = 0;

        var screens = Forms.Screen.AllScreens;
        DisplayCombo.SelectedIndex = Math.Clamp(s.SelectedDisplayIndex, 0, Math.Max(0, screens.Length - 1));

        // Appearance
        FrostedGlassCheck.IsChecked = s.FrostedGlass;
        PageIconsCheck.IsChecked = s.ShowPageIconsOnHover;

        // Music
        ShowLyricsCheck.IsChecked = s.ShowLyrics;
        LyricsOffsetCombo.SelectedIndex = s.LyricsLeadSeconds switch
        {
            >= 0.9 => 3,
            >= 0.5 => 2,
            >= 0.2 => 1,
            _ => 0
        };

        // Widgets
        LeftWidgetCombo.SelectedItem = s.LeftWidget;
        RightWidgetCombo.SelectedItem = s.RightWidget;
        if (LeftWidgetCombo.SelectedIndex < 0) LeftWidgetCombo.SelectedIndex = 0;
        if (RightWidgetCombo.SelectedIndex < 0) RightWidgetCombo.SelectedIndex = 1;
        WorldCity1Combo.SelectedItem = s.WorldClockCity1;
        WorldCity2Combo.SelectedItem = s.WorldClockCity2;
        CountdownTitleBox.Text = s.CountdownTitle;
        CountdownDateBox.Text = s.CountdownDate;

        // Focus & Water
        WorkMinBox.Text = s.PomodoroWorkMin.ToString();
        ShortMinBox.Text = s.PomodoroShortMin.ToString();
        LongMinBox.Text = s.PomodoroLongMin.ToString();
        WaterCupCombo.SelectedItem = $"{s.WaterBottleMl} ml";
        if (WaterCupCombo.SelectedIndex < 0) WaterCupCombo.SelectedIndex = 1;
        WaterReminderCheck.IsChecked = s.WaterReminderEnabled;
        WaterIntervalCombo.SelectedItem = $"{s.WaterReminderMinutes} min";
        if (WaterIntervalCombo.SelectedIndex < 0) WaterIntervalCombo.SelectedIndex = 1;

        // Calendar & Prayer
        IcsUrlBox.Text = s.CalendarIcsUrl;
        PrayerCityCombo.SelectedItem = s.PrayerCity;
        if (PrayerCityCombo.SelectedIndex < 0) PrayerCityCombo.SelectedIndex = 0;
        PrayerMethodCombo.SelectedItem = s.PrayerMethod;
        if (PrayerMethodCombo.SelectedIndex < 0) PrayerMethodCombo.SelectedIndex = 0;
        PrayerAtTimeCheck.IsChecked = s.PrayerAlertAtTime;
        Prayer10MinCheck.IsChecked = s.PrayerAlert10MinBefore;
        PrayerPauseMediaCheck.IsChecked = s.PrayerPauseMedia;

        // Shelf & HUD
        EmptyShelfCheck.IsChecked = s.StartWithEmptyShelf;
        ClipLimitCombo.SelectedItem = $"{s.MaxClipboardItems} items";
        if (ClipLimitCombo.SelectedIndex < 0) ClipLimitCombo.SelectedIndex = 3;
        RememberClipCheck.IsChecked = s.RememberClipboardAfterRestart;
        ShowHudPillsCheck.IsChecked = s.ShowHudPills;
        HudCapsCheck.IsChecked = s.HudCapsLockIndicator;
        MsgPreviewCheck.IsChecked = s.ShowMessagePreview;

        RefreshHighlightButtons();
        RenderPagesManager();
    }

    private void RefreshHighlightButtons()
    {
        var s = _state.Settings;
        var accent = (Style)FindResource("AccentBtn");
        var normal = (Style)FindResource("PillBtn");

        SizeAutoBtn.Style = s.SizeScale == "Auto" ? accent : normal;
        Size100Btn.Style = s.SizeScale == "100%" ? accent : normal;
        Size115Btn.Style = s.SizeScale == "115%" ? accent : normal;
        Size130Btn.Style = s.SizeScale == "130%" ? accent : normal;
        Size150Btn.Style = s.SizeScale == "150%" ? accent : normal;

        StyleClassicBtn.Style = s.NotchStyle == "Classic" ? accent : normal;
        StyleFloatingBtn.Style = s.NotchStyle == "Floating" ? accent : normal;

        ThemeObsidianBtn.Style = s.ThemeStyle == "Obsidian" ? accent : normal;
        ThemeFrostedBtn.Style = s.ThemeStyle == "FrostedGlass" ? accent : normal;
        ThemeMidnightBtn.Style = s.ThemeStyle == "Midnight" ? accent : normal;
        ThemeSlateBtn.Style = s.ThemeStyle == "WarmSlate" ? accent : normal;

        TriggerHoverBtn.Style = s.OpenTrigger == "Hover" ? accent : normal;
        TriggerClickBtn.Style = s.OpenTrigger == "Click" ? accent : normal;

        AnimNormalBtn.Style = s.AnimationSpeed == "Normal" ? accent : normal;
        AnimFastBtn.Style = s.AnimationSpeed == "Fast" ? accent : normal;

        Water15Btn.Style = Math.Abs(s.WaterGoalLiters - 1.5) < 0.05 ? accent : normal;
        Water20Btn.Style = Math.Abs(s.WaterGoalLiters - 2.0) < 0.05 ? accent : normal;
        Water25Btn.Style = Math.Abs(s.WaterGoalLiters - 2.5) < 0.05 ? accent : normal;
        Water30Btn.Style = Math.Abs(s.WaterGoalLiters - 3.0) < 0.05 ? accent : normal;

        WeekSunBtn.Style = !s.CalendarWeekStartsMonday ? accent : normal;
        WeekMonBtn.Style = s.CalendarWeekStartsMonday ? accent : normal;
    }

    private void RenderPagesManager()
    {
        ActivePagesPanel.Children.Clear();
        HiddenPagesPanel.Children.Clear();

        var enabled = _state.Settings.EnabledPages;
        var pillStyle = (Style)FindResource("PillBtn");
        var ghostStyle = (Style)FindResource("GhostIconBtn");

        for (int i = 0; i < enabled.Count; i++)
        {
            var pageId = enabled[i];
            var meta = PageCatalog.Get(pageId);
            int idx = i;

            var card = CreatePageRowCard(meta, isEnabled: true, canMoveUp: idx > 0, canMoveDown: idx < enabled.Count - 1, canHide: enabled.Count > 1,
                onMoveUp: () =>
                {
                    (enabled[idx - 1], enabled[idx]) = (enabled[idx], enabled[idx - 1]);
                    CommitAndRefreshPages();
                },
                onMoveDown: () =>
                {
                    (enabled[idx + 1], enabled[idx]) = (enabled[idx], enabled[idx + 1]);
                    CommitAndRefreshPages();
                },
                onToggle: () =>
                {
                    if (enabled.Count <= 1) return;
                    enabled.Remove(pageId);
                    CommitAndRefreshPages();
                }, pillStyle, ghostStyle);

            ActivePagesPanel.Children.Add(card);
        }

        foreach (var meta in PageCatalog.All)
        {
            if (enabled.Contains(meta.Id, StringComparer.OrdinalIgnoreCase)) continue;
            var id = meta.Id;
            var card = CreatePageRowCard(meta, isEnabled: false, canMoveUp: false, canMoveDown: false, canHide: false,
                onMoveUp: () => { },
                onMoveDown: () => { },
                onToggle: () =>
                {
                    enabled.Add(id);
                    CommitAndRefreshPages();
                }, pillStyle, ghostStyle);
            HiddenPagesPanel.Children.Add(card);
        }
    }

    private static Border CreatePageRowCard(
        PageCatalog.PageMeta meta,
        bool isEnabled,
        bool canMoveUp,
        bool canMoveDown,
        bool canHide,
        Action onMoveUp,
        Action onMoveDown,
        Action onToggle,
        Style pillStyle,
        Style ghostStyle)
    {
        var card = new Border
        {
            Background = new SolidColorBrush(isEnabled ? WpfColor.FromArgb(22, 255, 255, 255) : WpfColor.FromArgb(12, 255, 255, 255)),
            BorderBrush = new SolidColorBrush(WpfColor.FromArgb(24, 255, 255, 255)),
            BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(10),
            Padding = new Thickness(12, 8, 10, 8),
            Margin = new Thickness(0, 0, 0, 6)
        };

        var grid = new Grid();
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

        var icon = new TextBlock
        {
            Text = meta.Icon,
            FontSize = 14,
            Foreground = isEnabled ? WpfBrushes.White : new SolidColorBrush(WpfColor.FromRgb(120, 130, 145)),
            Width = 24,
            VerticalAlignment = VerticalAlignment.Center
        };
        Grid.SetColumn(icon, 0);

        var info = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        info.Children.Add(new TextBlock
        {
            Text = meta.Title,
            Foreground = isEnabled ? WpfBrushes.White : new SolidColorBrush(WpfColor.FromRgb(165, 175, 190)),
            FontSize = 12.5,
            FontWeight = FontWeights.SemiBold
        });
        info.Children.Add(new TextBlock
        {
            Text = meta.Description,
            Foreground = new SolidColorBrush(WpfColor.FromRgb(115, 128, 145)),
            FontSize = 11
        });
        Grid.SetColumn(info, 1);

        var actions = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
        if (isEnabled)
        {
            var up = new System.Windows.Controls.Button { Content = "↑", Style = ghostStyle, IsEnabled = canMoveUp, Opacity = canMoveUp ? 1 : 0.3 };
            up.Click += (_, _) => onMoveUp();
            var down = new System.Windows.Controls.Button { Content = "↓", Style = ghostStyle, IsEnabled = canMoveDown, Opacity = canMoveDown ? 1 : 0.3, Margin = new Thickness(0, 0, 6, 0) };
            down.Click += (_, _) => onMoveDown();
            actions.Children.Add(up);
            actions.Children.Add(down);

            var hideBtn = new System.Windows.Controls.Button { Content = "Hide", Style = pillStyle, Padding = new Thickness(10, 3, 10, 3), IsEnabled = canHide, Opacity = canHide ? 1 : 0.4 };
            hideBtn.Click += (_, _) => onToggle();
            actions.Children.Add(hideBtn);
        }
        else
        {
            var showBtn = new System.Windows.Controls.Button { Content = "+ Show", Style = pillStyle, Padding = new Thickness(10, 3, 10, 3) };
            showBtn.Click += (_, _) => onToggle();
            actions.Children.Add(showBtn);
        }
        Grid.SetColumn(actions, 2);

        grid.Children.Add(icon);
        grid.Children.Add(info);
        grid.Children.Add(actions);
        card.Child = grid;
        return card;
    }

    private void CommitAndRefreshPages()
    {
        RenderPagesManager();
        _onSettingsChanged();
    }

    private void Nav_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not System.Windows.Controls.Button btn || btn.Tag is not string tag) return;
        var active = (Style)FindResource("SidebarNavBtnActive");
        var normal = (Style)FindResource("SidebarNavBtn");

        NavGeneralBtn.Style = tag == "General" ? active : normal;
        NavPagesBtn.Style = tag == "Pages" ? active : normal;
        NavAppearanceBtn.Style = tag == "Appearance" ? active : normal;
        NavMusicBtn.Style = tag == "Music" ? active : normal;
        NavWidgetsBtn.Style = tag == "Widgets" ? active : normal;
        NavFocusBtn.Style = tag == "Focus" ? active : normal;
        NavCalPrayerBtn.Style = tag == "CalPrayer" ? active : normal;
        NavShelfHudBtn.Style = tag == "ShelfHud" ? active : normal;

        SecGeneral.Visibility = tag == "General" ? Visibility.Visible : Visibility.Collapsed;
        SecPages.Visibility = tag == "Pages" ? Visibility.Visible : Visibility.Collapsed;
        SecAppearance.Visibility = tag == "Appearance" ? Visibility.Visible : Visibility.Collapsed;
        SecMusic.Visibility = tag == "Music" ? Visibility.Visible : Visibility.Collapsed;
        SecWidgets.Visibility = tag == "Widgets" ? Visibility.Visible : Visibility.Collapsed;
        SecFocus.Visibility = tag == "Focus" ? Visibility.Visible : Visibility.Collapsed;
        SecCalPrayer.Visibility = tag == "CalPrayer" ? Visibility.Visible : Visibility.Collapsed;
        SecShelfHud.Visibility = tag == "ShelfHud" ? Visibility.Visible : Visibility.Collapsed;
    }

    private void SettingChanged(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        SaveControlsToState();
        _onSettingsChanged();
    }

    private void PrayerCity_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_loading || PrayerCityCombo.SelectedItem is not string cityName) return;
        var preset = UtilityServices.PrayerCities.FirstOrDefault(c => c.Name == cityName);
        if (preset != null)
        {
            _state.Settings.PrayerCity = preset.Name;
            _state.Settings.PrayerLat = preset.Lat;
            _state.Settings.PrayerLon = preset.Lon;
            _state.Settings.PrayerMethod = preset.Method;
            _loading = true;
            PrayerMethodCombo.SelectedItem = preset.Method;
            _loading = false;
            _onSettingsChanged();
        }
    }

    private void SaveControlsToState()
    {
        var s = _state.Settings;
        s.MinimalNotch = MinimalNotchCheck.IsChecked == true;
        s.ShowDateTime = ShowDateTimeCheck.IsChecked == true;
        s.AutoHideFullscreen = AutoHideFsCheck.IsChecked == true;
        s.ReminderSounds = ReminderSoundsCheck.IsChecked == true;

        s.StatusRingMode = StatusRingCombo.SelectedIndex switch
        {
            0 => "None",
            2 => "Tasks",
            3 => "Battery",
            _ => "Water"
        };
        if (MascotCombo.SelectedItem is string m) s.MascotType = m;
        if (DisplayCombo.SelectedIndex >= 0) s.SelectedDisplayIndex = DisplayCombo.SelectedIndex;

        s.FrostedGlass = FrostedGlassCheck.IsChecked == true;
        s.ShowPageIconsOnHover = PageIconsCheck.IsChecked == true;

        s.ShowLyrics = ShowLyricsCheck.IsChecked == true;
        s.LyricsLeadSeconds = LyricsOffsetCombo.SelectedIndex switch
        {
            1 => 0.3,
            2 => 0.6,
            3 => 1.0,
            _ => 0.0
        };

        if (LeftWidgetCombo.SelectedItem is string lw) s.LeftWidget = lw;
        if (RightWidgetCombo.SelectedItem is string rw) s.RightWidget = rw;
        if (WorldCity1Combo.SelectedItem is string wc1) s.WorldClockCity1 = wc1;
        if (WorldCity2Combo.SelectedItem is string wc2) s.WorldClockCity2 = wc2;
        s.CountdownTitle = string.IsNullOrWhiteSpace(CountdownTitleBox.Text) ? "Milestone" : CountdownTitleBox.Text.Trim();
        s.CountdownDate = CountdownDateBox.Text.Trim();

        if (int.TryParse(WorkMinBox.Text, out var w)) s.PomodoroWorkMin = Math.Clamp(w, 1, 180);
        if (int.TryParse(ShortMinBox.Text, out var sh)) s.PomodoroShortMin = Math.Clamp(sh, 1, 60);
        if (int.TryParse(LongMinBox.Text, out var lo)) s.PomodoroLongMin = Math.Clamp(lo, 1, 90);

        if (WaterCupCombo.SelectedItem is string cup && int.TryParse(cup.Split(' ')[0], out var ml))
            s.WaterBottleMl = ml;
        s.WaterReminderEnabled = WaterReminderCheck.IsChecked == true;
        if (WaterIntervalCombo.SelectedItem is string wi && int.TryParse(wi.Split(' ')[0], out var wmin))
            s.WaterReminderMinutes = wmin;

        s.CalendarIcsUrl = IcsUrlBox.Text.Trim();
        if (PrayerMethodCombo.SelectedItem is string pm) s.PrayerMethod = pm;
        s.PrayerAlertAtTime = PrayerAtTimeCheck.IsChecked == true;
        s.PrayerAlert10MinBefore = Prayer10MinCheck.IsChecked == true;
        s.PrayerPauseMedia = PrayerPauseMediaCheck.IsChecked == true;

        s.StartWithEmptyShelf = EmptyShelfCheck.IsChecked == true;
        if (ClipLimitCombo.SelectedItem is string cl && int.TryParse(cl.Split(' ')[0], out var lim))
            s.MaxClipboardItems = lim;
        s.RememberClipboardAfterRestart = RememberClipCheck.IsChecked == true;
        s.ShowHudPills = ShowHudPillsCheck.IsChecked == true;
        s.HudCapsLockIndicator = HudCapsCheck.IsChecked == true;
        s.ShowMessagePreview = MsgPreviewCheck.IsChecked == true;
    }

    private void Size_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string v)
        {
            _state.Settings.SizeScale = v;
            RefreshHighlightButtons();
            _onSettingsChanged();
        }
    }

    private void Style_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string v)
        {
            _state.Settings.NotchStyle = v;
            RefreshHighlightButtons();
            _onSettingsChanged();
        }
    }

    private void Theme_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string v)
        {
            _state.Settings.ThemeStyle = v;
            RefreshHighlightButtons();
            _onSettingsChanged();
        }
    }

    private void Trigger_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string v)
        {
            _state.Settings.OpenTrigger = v;
            RefreshHighlightButtons();
            _onSettingsChanged();
        }
    }

    private void Anim_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string v)
        {
            _state.Settings.AnimationSpeed = v;
            RefreshHighlightButtons();
            _onSettingsChanged();
        }
    }

    private void WaterGoal_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string v &&
            double.TryParse(v, System.Globalization.CultureInfo.InvariantCulture, out var liters))
        {
            _state.Settings.WaterGoalLiters = liters;
            RefreshHighlightButtons();
            _onSettingsChanged();
        }
    }

    private void WeekStart_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button b && b.Tag is string v)
        {
            _state.Settings.CalendarWeekStartsMonday = v == "Mon";
            RefreshHighlightButtons();
            _onSettingsChanged();
        }
    }

    private async void SyncCalendar_Click(object sender, RoutedEventArgs e)
    {
        SaveControlsToState();
        await _onSyncCalendar();
    }

    private void TestHud_Click(object sender, RoutedEventArgs e) => _onTestHud();
    private void LaunchOcr_Click(object sender, RoutedEventArgs e) => _onLaunchOcr();
    private void QuitApp_Click(object sender, RoutedEventArgs e)
    {
        Close();
        _onQuitApp();
    }
}
