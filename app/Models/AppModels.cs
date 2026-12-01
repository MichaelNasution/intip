using System.IO;
using System.Text.Json;

namespace Intip.Models;

public static class PageCatalog
{
    public record PageMeta(string Id, string Title, string Icon, string Description);

    public static readonly PageMeta[] All =
    [
        new("Music", "Music", "♫", "Now playing controls, volume, and synced lyrics"),
        new("Pomodoro", "Pomodoro", "◷", "Calm focus timer with Focus, Short, and Long breaks"),
        new("Water", "Water", "💧", "Daily hydration progress and gentle drink reminders"),
        new("Todo", "To-Do", "✓", "Clean daily task checklist"),
        new("Shelf", "Shelf", "❐", "Drag-and-drop file shelf and 50-item clipboard history"),
        new("Today", "Today", "☀", "At-a-glance daily greeting, next event, and tasks left"),
        new("Widgets", "Widgets", "◫", "Two customizable widgets side-by-side"),
        new("Calendar", "Calendar", "▦", "Month/Week schedule and Google Calendar sync"),
        new("Prayer", "Prayer", "☾", "Worldwide offline solar prayer times & countdown"),
        new("Tools", "Tools", "✦", "Instant math, currency, units, translation, OCR & notes")
    ];

    public static readonly string[] DefaultEnabled = ["Music", "Pomodoro", "Water", "Todo", "Shelf"];

    public static PageMeta Get(string id) =>
        All.FirstOrDefault(p => p.Id.Equals(id, StringComparison.OrdinalIgnoreCase)) ?? All[0];
}

public class AppSettings
{
    // General
    public string NotchStyle { get; set; } = "Classic";        // Classic, Floating
    public string SizeScale { get; set; } = "100%";            // Auto, 100%, 115%, 130%, 150%
    public bool MinimalNotch { get; set; } = false;
    public string MascotType { get; set; } = "None";           // None, Cat, Ghost, Orb
    public bool ShowDateTime { get; set; } = true;
    public string StatusRingMode { get; set; } = "Water";      // None, Water, Tasks, Battery
    public bool ReminderSounds { get; set; } = true;
    public bool AutoHideFullscreen { get; set; } = true;
    public int SelectedDisplayIndex { get; set; } = 0;

    // Pages (IN YOUR NOTCH order — not all features shown at once!)
    public List<string> EnabledPages { get; set; } = [.. PageCatalog.DefaultEnabled];

    // Appearance & Behavior (exact defaults from settings table 0x1401401c0)
    public bool FrostedGlass { get; set; } = true;
    public int GlassTintPercent { get; set; } = 40;            // 0x28 = 40%
    public string ThemeStyle { get; set; } = "Obsidian";       // Obsidian, FrostedGlass, Midnight, WarmSlate
    public string OpenTrigger { get; set; } = "Hover";         // Hover (open_click=0), Click (1)
    public bool ShowPageIconsOnHover { get; set; } = true;     // page_icons=1
    public string AnimationSpeed { get; set; } = "Normal";     // Normal (0), Fast (1 -> dt * 1.35)

    // Music & Lyrics
    public bool ShowLyrics { get; set; } = true;
    public double LyricsLeadSeconds { get; set; } = 0.0;       // 0, 0.3, 0.6, 1.0

    // Widgets (2 slots: Left & Right)
    public string LeftWidget { get; set; } = "Weather";        // Weather, This week, Next prayer, Focus today, World clock, Moon, Countdown
    public string RightWidget { get; set; } = "Focus today";
    public string WorldClockCity1 { get; set; } = "Tokyo";
    public string WorldClockCity2 { get; set; } = "London";
    public string CountdownTitle { get; set; } = "Milestone";
    public string CountdownDate { get; set; } = DateTime.Today.AddDays(14).ToString("yyyy-MM-dd");

    // Pomodoro & Water
    public int PomodoroWorkMin { get; set; } = 25;
    public int PomodoroShortMin { get; set; } = 5;
    public int PomodoroLongMin { get; set; } = 15;
    public double WaterGoalLiters { get; set; } = 2.0;         // 1.5, 2.0, 2.5, 3.0
    public int WaterBottleMl { get; set; } = 250;              // per drink/glass
    public int WaterConsumedMl { get; set; } = 750;
    public string WaterDate { get; set; } = DateTime.Now.ToString("yyyy-MM-dd");
    public int WaterReminderMinutes { get; set; } = 45;
    public bool WaterReminderEnabled { get; set; } = true;

    // To-Do & Calendar (exact defaults from 0x1401401c0)
    public bool TodoReminderStart { get; set; } = true;
    public bool TodoReminderEnd { get; set; } = true;
    public int TodoSnoozeMinutes { get; set; } = 10;           // 5, 10, 15 (default 10)
    public bool CalendarWeekStartsMonday { get; set; } = false; // week_monday=0 (Sunday)
    public string CalendarDefaultView { get; set; } = "Month"; // calendar_week=0 (Month)
    public string CalendarIcsUrl { get; set; } = "";

    // Prayer
    public string PrayerCity { get; set; } = "Jakarta";
    public double PrayerLat { get; set; } = -6.2088;
    public double PrayerLon { get; set; } = 106.8456;
    public string PrayerMethod { get; set; } = "Kemenag";
    public bool PrayerAlertAtTime { get; set; } = true;
    public bool PrayerAlert10MinBefore { get; set; } = false;
    public bool PrayerPauseMedia { get; set; } = false;

    // Shelf & Clipboard (all Pro limits free!)
    public bool StartWithEmptyShelf { get; set; } = false;
    public int MaxClipboardItems { get; set; } = 50;
    public bool RememberClipboardAfterRestart { get; set; } = true;

    // HUD & Notifications (exact defaults from 0x1401401c0)
    public bool ShowHudPills { get; set; } = true;             // notifications=1
    public bool ShowMessagePreview { get; set; } = false;      // notification_preview=0 (private by default)
    public bool HudVolumeIndicator { get; set; } = true;
    public bool HudCapsLockIndicator { get; set; } = true;

    public int WaterGoalMl => (int)Math.Round(Math.Max(0.5, WaterGoalLiters) * 1000);

    public double ScaleMultiplier => SizeScale switch
    {
        "115%" => 1.15,
        "130%" => 1.30,
        "150%" => 1.50,
        _ => 1.0
    };

    public void EnsureValidPages()
    {
        var validIds = PageCatalog.All.Select(p => p.Id).ToHashSet(StringComparer.OrdinalIgnoreCase);
        EnabledPages = (EnabledPages ?? [])
            .Where(id => validIds.Contains(id))
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .ToList();
        if (EnabledPages.Count == 0)
            EnabledPages = [.. PageCatalog.DefaultEnabled];
    }
}

public class ShelfItem
{
    public string Id { get; set; } = Guid.NewGuid().ToString("N")[..8];
    public string FullPath { get; set; } = "";
    public string FileName { get; set; } = "";
    public long SizeBytes { get; set; }
    public DateTime AddedAt { get; set; } = DateTime.Now;

    public string SizeLabel
    {
        get
        {
            if (SizeBytes < 1024) return $"{SizeBytes} B";
            if (SizeBytes < 1024 * 1024) return $"{SizeBytes / 1024.0:0.0} KB";
            if (SizeBytes < 1024L * 1024 * 1024) return $"{SizeBytes / (1024.0 * 1024):0.0} MB";
            return $"{SizeBytes / (1024.0 * 1024 * 1024):0.00} GB";
        }
    }

    public string ExtensionBadge
    {
        get
        {
            var ext = Path.GetExtension(FileName).TrimStart('.').ToUpperInvariant();
            if (string.IsNullOrEmpty(ext)) return Directory.Exists(FullPath) ? "DIR" : "FILE";
            return ext.Length > 4 ? ext[..4] : ext;
        }
    }
}

public class ClipboardEntry
{
    public string Id { get; set; } = Guid.NewGuid().ToString("N")[..8];
    public string Text { get; set; } = "";
    public DateTime CopiedAt { get; set; } = DateTime.Now;
    public bool IsPinned { get; set; }

    public string Preview
    {
        get
        {
            var clean = Text.Replace("\r", " ").Replace("\n", " ").Trim();
            return clean.Length > 58 ? clean[..58] + "…" : clean;
        }
    }

    public string TimeLabel => CopiedAt.ToString("HH:mm");
}

public class TodoItem
{
    public string Id { get; set; } = Guid.NewGuid().ToString("N")[..8];
    public string Title { get; set; } = "";
    public string DueLabel { get; set; } = "Today";
    public bool IsDone { get; set; }
    public bool IsHighPriority { get; set; }
}

public class CalendarEventItem
{
    public string Id { get; set; } = Guid.NewGuid().ToString("N")[..8];
    public string Title { get; set; } = "";
    public DateTime Start { get; set; } = DateTime.Now.AddHours(1);
    public DateTime End { get; set; } = DateTime.Now.AddHours(2);
    public string Source { get; set; } = "Local";

    public string TimeRange => $"{Start:HH:mm} - {End:HH:mm}";
}

public class LyricLine
{
    public double TimeSeconds { get; set; }
    public string Text { get; set; } = "";
}

public class AppState
{
    public int SchemaVersion { get; set; } = 2;
    public AppSettings Settings { get; set; } = new();
    public List<ShelfItem> Shelf { get; set; } = [];
    public List<ClipboardEntry> ClipboardHistory { get; set; } = [];
    public List<TodoItem> Todos { get; set; } = [];
    public List<CalendarEventItem> Events { get; set; } = [];
    public string QuickNote { get; set; } = "";
    public int CompletedPomodorosToday { get; set; } = 2;
    public int FocusMinutesToday { get; set; } = 50;
}

public static class StateStore
{
    private static readonly string DataDir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "Intip");

    private static readonly string StateFile = Path.Combine(DataDir, "state_v2.json");

    private static readonly JsonSerializerOptions JsonOpts = new()
    {
        WriteIndented = true
    };

    public static AppState Load()
    {
        try
        {
            if (File.Exists(StateFile))
            {
                var json = File.ReadAllText(StateFile);
                var state = JsonSerializer.Deserialize<AppState>(json, JsonOpts);
                if (state != null)
                {
                    state.Settings ??= new AppSettings();
                    state.Settings.EnsureValidPages();
                    ResetDailyCountersIfNeeded(state);
                    if (state.Settings.StartWithEmptyShelf)
                        state.Shelf.Clear();
                    if (!state.Settings.RememberClipboardAfterRestart)
                        state.ClipboardHistory = state.ClipboardHistory.Where(c => c.IsPinned).ToList();
                    return state;
                }
            }
        }
        catch
        {
            // Fall through to clean default state
        }

        return CreateDefaultState();
    }

    public static void Save(AppState state)
    {
        try
        {
            Directory.CreateDirectory(DataDir);
            var json = JsonSerializer.Serialize(state, JsonOpts);
            File.WriteAllText(StateFile, json);
        }
        catch
        {
            // Ignore IO errors during shutdown
        }
    }

    private static void ResetDailyCountersIfNeeded(AppState state)
    {
        var today = DateTime.Now.ToString("yyyy-MM-dd");
        if (state.Settings.WaterDate != today)
        {
            state.Settings.WaterDate = today;
            state.Settings.WaterConsumedMl = 0;
            state.CompletedPomodorosToday = 0;
            state.FocusMinutesToday = 0;
        }
    }

    public static AppState CreateDefaultState()
    {
        var now = DateTime.Now;
        return new AppState
        {
            SchemaVersion = 2,
            Settings = new AppSettings(),
            Todos =
            [
                new() { Title = "Review design notes", DueLabel = "14:00", IsHighPriority = true },
                new() { Title = "Sort files into shelf", DueLabel = "16:30" },
                new() { Title = "Stretch break", DueLabel = "Today", IsDone = true }
            ],
            Events =
            [
                new() { Title = "Deep Focus Block", Start = now.Date.AddHours(Math.Min(21, now.Hour + 1)), End = now.Date.AddHours(Math.Min(22, now.Hour + 2)), Source = "Local" },
                new() { Title = "Evening Wrap-up", Start = now.Date.AddHours(20), End = now.Date.AddHours(20).AddMinutes(30), Source = "Local" }
            ],
            ClipboardHistory =
            [
                new() { Text = "Copied text waits here, ready to paste again.", CopiedAt = now.AddMinutes(-5), IsPinned = true }
            ],
            QuickNote = "Tip: Press Ctrl+Alt+Space for quick math, currency, or translation, or Ctrl+Alt+T for Smart OCR.",
            CompletedPomodorosToday = 2,
            FocusMinutesToday = 50
        };
    }
}
