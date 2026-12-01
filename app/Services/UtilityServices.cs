using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Net.Http;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using NotchFlow.Models;

namespace NotchFlow.Services;

public static class UtilityServices
{
    private static readonly HttpClient Http = new() { Timeout = TimeSpan.FromSeconds(8) };

    // ==================== 1. SMART QUICK COMMAND / MATH / UNIT / CURRENCY ====================
    public static string EvaluateSmartInput(string input)
    {
        if (string.IsNullOrWhiteSpace(input)) return "";
        var expr = input.Trim();
        if (expr.StartsWith('=')) expr = expr[1..].Trim();

        // Check currency conversion: "$100 to idr", "100 usd to idr", "50 eur in usd"
        var curMatch = Regex.Match(expr, @"^(\$?)(\d+(?:[.,]\d+)?)\s*([a-zA-Z]{3})?\s+(?:to|in)\s+([a-zA-Z]{3})$", RegexOptions.IgnoreCase);
        if (curMatch.Success)
        {
            var dollarSign = curMatch.Groups[1].Value == "$";
            var amtStr = curMatch.Groups[2].Value.Replace(",", "");
            var from = !string.IsNullOrEmpty(curMatch.Groups[3].Value) ? curMatch.Groups[3].Value.ToUpperInvariant() : (dollarSign ? "USD" : "");
            var to = curMatch.Groups[4].Value.ToUpperInvariant();
            if (!string.IsNullOrEmpty(from) && _ratesPerUsd.ContainsKey(from) && _ratesPerUsd.ContainsKey(to) &&
                double.TryParse(amtStr, NumberStyles.Any, CultureInfo.InvariantCulture, out var amt))
            {
                double res = ConvertCurrency(amt, from, to);
                string fmt = res >= 100 ? $"{res:N2} {to}" : $"{res:0.####} {to}";
                return $"{amt:0.##} {from} = {fmt}";
            }
        }

        // Check simple unit conversions: "<num> <from> to <to>"
        var unitMatch = Regex.Match(expr, @"^(-?\d+(?:\.\d+)?)\s*([a-zA-Z°]+)\s+(?:to|in)\s+([a-zA-Z°]+)$", RegexOptions.IgnoreCase);
        if (unitMatch.Success)
        {
            double val = double.Parse(unitMatch.Groups[1].Value, CultureInfo.InvariantCulture);
            string from = unitMatch.Groups[2].Value.ToLowerInvariant().TrimStart('°');
            string to = unitMatch.Groups[3].Value.ToLowerInvariant().TrimStart('°');
            var converted = TryConvertUnit(val, from, to);
            if (converted.HasValue)
                return $"{val:0.##} {from.ToUpperInvariant()} = {converted.Value:0.####} {to.ToUpperInvariant()}";
        }

        try
        {
            var result = MathExpressionParser.Evaluate(expr);
            if (double.IsNaN(result) || double.IsInfinity(result))
                return "Undefined";
            return Math.Abs(result - Math.Round(result)) < 1e-9
                ? Math.Round(result).ToString("N0", CultureInfo.InvariantCulture)
                : result.ToString("0.######", CultureInfo.InvariantCulture);
        }
        catch
        {
            return "";
        }
    }

    private static double? TryConvertUnit(double v, string f, string t)
    {
        if (f == t) return v;
        if (f == "c" && t == "f") return v * 9.0 / 5.0 + 32.0;
        if (f == "f" && t == "c") return (v - 32.0) * 5.0 / 9.0;
        if (f == "c" && t == "k") return v + 273.15;
        if (f == "k" && t == "c") return v - 273.15;

        var len = new Dictionary<string, double>
        {
            ["mm"] = 0.001, ["cm"] = 0.01, ["m"] = 1.0, ["km"] = 1000.0,
            ["in"] = 0.0254, ["ft"] = 0.3048, ["yd"] = 0.9144, ["mi"] = 1609.344
        };
        if (len.TryGetValue(f, out var lf) && len.TryGetValue(t, out var lt))
            return v * lf / lt;

        var wt = new Dictionary<string, double>
        {
            ["mg"] = 0.001, ["g"] = 1.0, ["kg"] = 1000.0, ["oz"] = 28.349523, ["lb"] = 453.59237, ["lbs"] = 453.59237
        };
        if (wt.TryGetValue(f, out var wf) && wt.TryGetValue(t, out var wt2))
            return v * wf / wt2;

        var data = new Dictionary<string, double>
        {
            ["kb"] = 1.0 / 1024.0, ["mb"] = 1.0, ["gb"] = 1024.0, ["tb"] = 1024.0 * 1024.0
        };
        if (data.TryGetValue(f, out var df) && data.TryGetValue(t, out var dt))
            return v * df / dt;

        return null;
    }

    // ==================== 2. CURRENCY CONVERTER ====================
    private static Dictionary<string, double> _ratesPerUsd = new(StringComparer.OrdinalIgnoreCase)
    {
        ["USD"] = 1.0,
        ["IDR"] = 16205.0,
        ["EUR"] = 0.92,
        ["GBP"] = 0.79,
        ["JPY"] = 154.0,
        ["SGD"] = 1.34,
        ["MYR"] = 4.45,
        ["AUD"] = 1.54,
        ["CAD"] = 1.40,
        ["CNY"] = 7.25,
        ["KRW"] = 1395.0,
        ["INR"] = 84.5,
        ["THB"] = 34.5,
        ["PHP"] = 58.6,
        ["VND"] = 25400.0,
        ["CHF"] = 0.88,
        ["SAR"] = 3.75,
        ["AED"] = 3.67
    };

    private static DateTime _ratesFetchedAt = DateTime.MinValue;
    public static bool UsingLiveRates { get; private set; }
    public static string[] SupportedCurrencies => _ratesPerUsd.Keys.ToArray();

    public static async Task<bool> RefreshCurrencyRatesAsync()
    {
        if ((DateTime.UtcNow - _ratesFetchedAt).TotalMinutes < 30 && UsingLiveRates)
            return true;

        try
        {
            var json = await Http.GetStringAsync("https://open.er-api.com/v6/latest/USD");
            using var doc = JsonDocument.Parse(json);
            if (doc.RootElement.TryGetProperty("rates", out var rates))
            {
                var updated = new Dictionary<string, double>(_ratesPerUsd, StringComparer.OrdinalIgnoreCase);
                foreach (var key in _ratesPerUsd.Keys)
                {
                    if (rates.TryGetProperty(key, out var val) && val.TryGetDouble(out var d))
                        updated[key] = d;
                }
                _ratesPerUsd = updated;
                _ratesFetchedAt = DateTime.UtcNow;
                UsingLiveRates = true;
                return true;
            }
        }
        catch { }
        return false;
    }

    public static double ConvertCurrency(double amount, string from, string to)
    {
        if (!_ratesPerUsd.TryGetValue(from, out var rFrom)) rFrom = 1.0;
        if (!_ratesPerUsd.TryGetValue(to, out var rTo)) rTo = 1.0;
        return (amount / rFrom) * rTo;
    }

    // ==================== 3. WEATHER (MET NORWAY) + MOON + WORLD CLOCK ====================
    public record WeatherSnapshot(double TempC, string Summary, string Icon, bool IsLive);

    private static WeatherSnapshot _cachedWeather = new(29, "Partly cloudy", "⛅", false);
    private static DateTime _weatherFetchedAt = DateTime.MinValue;

    public static WeatherSnapshot CachedWeather => _cachedWeather;

    public static async Task<WeatherSnapshot> FetchWeatherAsync(double lat, double lon)
    {
        if ((DateTime.UtcNow - _weatherFetchedAt).TotalMinutes < 25 && _cachedWeather.IsLive)
            return _cachedWeather;

        try
        {
            var url = $"https://api.met.no/weatherapi/locationforecast/2.0/compact?lat={lat.ToString("0.####", CultureInfo.InvariantCulture)}&lon={lon.ToString("0.####", CultureInfo.InvariantCulture)}";
            using var req = new HttpRequestMessage(HttpMethod.Get, url);
            req.Headers.UserAgent.ParseAdd("NotchFlow/2.0 (Windows Desktop)");
            using var resp = await Http.SendAsync(req);
            if (resp.IsSuccessStatusCode)
            {
                var json = await resp.Content.ReadAsStringAsync();
                using var doc = JsonDocument.Parse(json);
                var ts = doc.RootElement.GetProperty("properties").GetProperty("timeseries");
                if (ts.GetArrayLength() > 0)
                {
                    var data = ts[0].GetProperty("data");
                    double temp = data.GetProperty("instant").GetProperty("details").GetProperty("air_temperature").GetDouble();
                    string code = "partlycloudy";
                    if (data.TryGetProperty("next_1_hours", out var n1) &&
                        n1.TryGetProperty("summary", out var sum) &&
                        sum.TryGetProperty("symbol_code", out var sc))
                    {
                        code = sc.GetString() ?? code;
                    }
                    var (label, icon) = MapMetSymbol(code);
                    _cachedWeather = new WeatherSnapshot(Math.Round(temp), label, icon, true);
                    _weatherFetchedAt = DateTime.UtcNow;
                    return _cachedWeather;
                }
            }
        }
        catch { }

        return _cachedWeather;
    }

    private static (string Label, string Icon) MapMetSymbol(string code)
    {
        var c = code.ToLowerInvariant();
        if (c.Contains("thunder")) return ("Thunderstorm", "⛈");
        if (c.Contains("rain") || c.Contains("sleet")) return ("Rain", "🌧");
        if (c.Contains("snow")) return ("Snow", "❄");
        if (c.Contains("fog")) return ("Fog", "🌫");
        if (c.Contains("cloudy") && !c.Contains("partly")) return ("Cloudy", "☁");
        if (c.Contains("partly") || c.Contains("fair")) return (c.Contains("night") ? "Fair night" : "Partly cloudy", c.Contains("night") ? "🌙" : "⛅");
        return (c.Contains("night") ? "Clear night" : "Clear sky", c.Contains("night") ? "🌙" : "☀");
    }

    public static (string Name, string Icon, int IlluminationPct) GetMoonPhase(DateTime date)
    {
        const double synodic = 29.53058867;
        var knownNewMoon = new DateTime(2000, 1, 6, 18, 14, 0, DateTimeKind.Utc);
        double days = (date.ToUniversalTime() - knownNewMoon).TotalDays;
        double age = ((days % synodic) + synodic) % synodic;
        double phase = age / synodic;
        int illum = (int)Math.Round((1 - Math.Cos(2 * Math.PI * phase)) * 50);

        return phase switch
        {
            < 0.03 or > 0.97 => ("New Moon", "🌑", illum),
            < 0.22 => ("Waxing Crescent", "🌒", illum),
            < 0.28 => ("First Quarter", "🌓", illum),
            < 0.47 => ("Waxing Gibbous", "🌔", illum),
            < 0.53 => ("Full Moon", "🌕", illum),
            < 0.72 => ("Waning Gibbous", "🌖", illum),
            < 0.78 => ("Last Quarter", "🌗", illum),
            _ => ("Waning Crescent", "🌘", illum)
        };
    }

    public static readonly (string City, double UtcOffsetHours)[] WorldClockCities =
    [
        ("Jakarta", 7),
        ("Singapore", 8),
        ("Tokyo", 9),
        ("Seoul", 9),
        ("Sydney", 11),
        ("Dubai", 4),
        ("Riyadh", 3),
        ("London", 0),
        ("Paris", 1),
        ("New York", -5),
        ("Los Angeles", -8)
    ];

    public static string GetWorldClockTime(string city)
    {
        var item = WorldClockCities.FirstOrDefault(c => c.City.Equals(city, StringComparison.OrdinalIgnoreCase));
        double offset = string.IsNullOrEmpty(item.City) ? 0 : item.UtcOffsetHours;
        return DateTime.UtcNow.AddHours(offset).ToString("HH:mm");
    }

    // ==================== 4. QUICK TRANSLATOR ====================
    public static readonly (string Code, string Name)[] Languages =
    [
        ("en", "English"),
        ("id", "Indonesian"),
        ("ja", "Japanese"),
        ("ko", "Korean"),
        ("es", "Spanish"),
        ("fr", "French"),
        ("de", "German"),
        ("zh-CN", "Chinese"),
        ("ar", "Arabic"),
        ("ms", "Malay")
    ];

    public static async Task<string> TranslateAsync(string text, string fromLang, string toLang)
    {
        if (string.IsNullOrWhiteSpace(text)) return "";
        if (fromLang == toLang) return text;

        try
        {
            var url = $"https://api.mymemory.translated.net/get?q={Uri.EscapeDataString(text.Trim())}&langpair={Uri.EscapeDataString(fromLang)}|{Uri.EscapeDataString(toLang)}";
            var json = await Http.GetStringAsync(url);
            using var doc = JsonDocument.Parse(json);
            if (doc.RootElement.TryGetProperty("responseData", out var data) &&
                data.TryGetProperty("translatedText", out var translated))
            {
                var res = translated.GetString();
                if (!string.IsNullOrWhiteSpace(res)) return res;
            }
        }
        catch
        {
            return "Offline — connect to internet to translate.";
        }
        return "Translation unavailable right now.";
    }

    // ==================== 5. SYNCED LYRICS (LRCLIB) ====================
    public static List<LyricLine> GetDefaultDemoLyrics() =>
    [
        new() { TimeSeconds = 0, Text = "Soft city lights glowing through the glass" },
        new() { TimeSeconds = 4, Text = "Calm focus beats floating up above" },
        new() { TimeSeconds = 8, Text = "Quiet by design, right at the top edge" },
        new() { TimeSeconds = 12, Text = "Drag files, stay hydrated, keep your rhythm" },
        new() { TimeSeconds = 16, Text = "Play any track to sync live lyrics here" }
    ];

    public static async Task<List<LyricLine>> FetchSyncedLyricsAsync(string title, string artist)
    {
        if (string.IsNullOrWhiteSpace(title) || title == "Midnight Lo-Fi")
            return GetDefaultDemoLyrics();

        try
        {
            var query = Uri.EscapeDataString($"{title} {artist}".Trim());
            var url = $"https://lrclib.net/api/search?q={query}";
            using var req = new HttpRequestMessage(HttpMethod.Get, url);
            req.Headers.UserAgent.ParseAdd("NotchFlow/2.0 (Windows Desktop)");
            using var resp = await Http.SendAsync(req);
            if (!resp.IsSuccessStatusCode) return GetDefaultDemoLyrics();

            var json = await resp.Content.ReadAsStringAsync();
            using var doc = JsonDocument.Parse(json);
            if (doc.RootElement.ValueKind == JsonValueKind.Array && doc.RootElement.GetArrayLength() > 0)
            {
                foreach (var item in doc.RootElement.EnumerateArray())
                {
                    if (item.TryGetProperty("syncedLyrics", out var syncedEl) &&
                        syncedEl.ValueKind == JsonValueKind.String)
                    {
                        var parsed = ParseLrc(syncedEl.GetString() ?? "");
                        if (parsed.Count > 0) return parsed;
                    }
                }
                var first = doc.RootElement[0];
                if (first.TryGetProperty("plainLyrics", out var plainEl) &&
                    plainEl.ValueKind == JsonValueKind.String)
                {
                    var lines = (plainEl.GetString() ?? "")
                        .Split('\n', StringSplitOptions.RemoveEmptyEntries)
                        .Select((l, idx) => new LyricLine { TimeSeconds = idx * 4.0, Text = l.Trim() })
                        .Where(x => x.Text.Length > 0)
                        .ToList();
                    if (lines.Count > 0) return lines;
                }
            }
        }
        catch { }

        return GetDefaultDemoLyrics();
    }

    public static List<LyricLine> ParseLrc(string lrc)
    {
        var list = new List<LyricLine>();
        var rx = new Regex(@"\[(\d+):(\d+(?:\.\d+)?)\]\s*(.*)");
        foreach (var rawLine in lrc.Split('\n'))
        {
            var m = rx.Match(rawLine.Trim());
            if (!m.Success) continue;
            if (int.TryParse(m.Groups[1].Value, out var min) &&
                double.TryParse(m.Groups[2].Value, CultureInfo.InvariantCulture, out var sec))
            {
                var txt = m.Groups[3].Value.Trim();
                if (!string.IsNullOrEmpty(txt))
                    list.Add(new LyricLine { TimeSeconds = min * 60 + sec, Text = txt });
            }
        }
        return list.OrderBy(l => l.TimeSeconds).ToList();
    }

    // ==================== 6. WORLDWIDE PRAYER TIMES (OFFLINE SOLAR MATH) ====================
    public record PrayerCityPreset(string Name, double Lat, double Lon, string Method);
    public record PrayerSchedule(string Name, TimeSpan Time);

    public static readonly PrayerCityPreset[] PrayerCities =
    [
        new("Jakarta", -6.2088, 106.8456, "Kemenag"),
        new("Surabaya", -7.2575, 112.7521, "Kemenag"),
        new("Bandung", -6.9175, 107.6191, "Kemenag"),
        new("Yogyakarta", -7.7956, 110.3695, "Kemenag"),
        new("Medan", 3.5952, 98.6722, "Kemenag"),
        new("Makassar", -5.1477, 119.4327, "Kemenag"),
        new("Kuala Lumpur", 3.1390, 101.6869, "JAKIM"),
        new("Singapore", 1.3521, 103.8198, "MUIS"),
        new("Mecca", 21.4225, 39.8262, "UmmAlQura"),
        new("Cairo", 30.0444, 31.2357, "Egyptian"),
        new("London", 51.5074, -0.1278, "MWL"),
        new("New York", 40.7128, -74.0060, "ISNA"),
        new("Tokyo", 35.6762, 139.6503, "MWL")
    ];

    public static readonly string[] PrayerMethods = ["Kemenag", "JAKIM", "MUIS", "MWL", "ISNA", "Egyptian", "UmmAlQura"];

    public static List<PrayerSchedule> ComputePrayerTimes(DateTime date, double lat, double lon, string method)
    {
        double tz = TimeZoneInfo.Local.GetUtcOffset(date).TotalHours;
        double julian = ToJulianDay(date.Year, date.Month, date.Day) - lon / (15.0 * 24.0);
        var (decl, eqTime) = SunPosition(julian + 0.5);

        double dhuhr = FixHour(12 + tz - lon / 15.0 - eqTime);

        var (fajrAngle, ishaAngle, ishaMinutesAfterMaghrib) = method switch
        {
            "Kemenag" or "JAKIM" or "MUIS" => (20.0, 18.0, 0.0),
            "ISNA" => (15.0, 15.0, 0.0),
            "Egyptian" => (19.5, 17.5, 0.0),
            "UmmAlQura" => (18.5, 0.0, 90.0),
            _ => (18.0, 17.0, 0.0)
        };

        double sunrise = dhuhr - SunAngleTime(0.833, lat, decl);
        double maghrib = dhuhr + SunAngleTime(0.833, lat, decl);
        double fajr = dhuhr - SunAngleTime(fajrAngle, lat, decl);
        double isha = ishaMinutesAfterMaghrib > 0
            ? maghrib + ishaMinutesAfterMaghrib / 60.0
            : dhuhr + SunAngleTime(ishaAngle, lat, decl);

        double asrAngle = -RadToDeg(Math.Atan(1.0 / (1.0 + Math.Tan(DegToRad(Math.Abs(lat - decl))))));
        double asr = dhuhr + SunAngleTime(-asrAngle, lat, decl);

        return
        [
            new("Fajr", HoursToTimeSpan(fajr)),
            new("Sunrise", HoursToTimeSpan(sunrise)),
            new("Dhuhr", HoursToTimeSpan(dhuhr)),
            new("Asr", HoursToTimeSpan(asr)),
            new("Maghrib", HoursToTimeSpan(maghrib)),
            new("Isha", HoursToTimeSpan(isha))
        ];
    }

    public static (PrayerSchedule Next, TimeSpan Remaining) GetNextPrayer(List<PrayerSchedule> schedules, DateTime now)
    {
        var tod = now.TimeOfDay;
        foreach (var s in schedules)
        {
            if (s.Name == "Sunrise") continue;
            if (s.Time > tod) return (s, s.Time - tod);
        }
        var fajrTomorrow = schedules[0];
        return (fajrTomorrow, TimeSpan.FromHours(24) - tod + fajrTomorrow.Time);
    }

    private static double ToJulianDay(int y, int m, int d)
    {
        if (m <= 2) { y -= 1; m += 12; }
        double a = Math.Floor(y / 100.0);
        double b = 2 - a + Math.Floor(a / 4.0);
        return Math.Floor(365.25 * (y + 4716)) + Math.Floor(30.6001 * (m + 1)) + d + b - 1524.5;
    }

    private static (double Decl, double EqTime) SunPosition(double jd)
    {
        double d = jd - 2451545.0;
        double g = FixAngle(357.529 + 0.98560028 * d);
        double q = FixAngle(280.459 + 0.98564736 * d);
        double l = FixAngle(q + 1.915 * Math.Sin(DegToRad(g)) + 0.020 * Math.Sin(DegToRad(2 * g)));
        double e = 23.439 - 0.00000036 * d;
        double ra = RadToDeg(Math.Atan2(Math.Cos(DegToRad(e)) * Math.Sin(DegToRad(l)), Math.Cos(DegToRad(l)))) / 15.0;
        double decl = RadToDeg(Math.Asin(Math.Sin(DegToRad(e)) * Math.Sin(DegToRad(l))));
        double eqTime = q / 15.0 - FixHour(ra);
        return (decl, eqTime);
    }

    private static double SunAngleTime(double angleDeg, double lat, double decl)
    {
        double num = -Math.Sin(DegToRad(angleDeg)) - Math.Sin(DegToRad(lat)) * Math.Sin(DegToRad(decl));
        double den = Math.Cos(DegToRad(lat)) * Math.Cos(DegToRad(decl));
        double val = Math.Clamp(num / den, -1.0, 1.0);
        return RadToDeg(Math.Acos(val)) / 15.0;
    }

    private static double DegToRad(double d) => d * Math.PI / 180.0;
    private static double RadToDeg(double r) => r * 180.0 / Math.PI;
    private static double FixAngle(double a) { a %= 360; return a < 0 ? a + 360 : a; }
    private static double FixHour(double h) { h %= 24; return h < 0 ? h + 24 : h; }
    private static TimeSpan HoursToTimeSpan(double h)
    {
        h = FixHour(h);
        int mins = (int)Math.Round(h * 60);
        return TimeSpan.FromMinutes(Math.Clamp(mins, 0, 1439));
    }

    // ==================== 7. ICAL / GOOGLE CALENDAR SYNC ====================
    public static async Task<List<CalendarEventItem>> FetchIcsEventsAsync(string url)
    {
        var list = new List<CalendarEventItem>();
        if (string.IsNullOrWhiteSpace(url)) return list;

        try
        {
            var ics = await Http.GetStringAsync(url.Trim());
            var blocks = ics.Split("BEGIN:VEVENT", StringSplitOptions.RemoveEmptyEntries);
            var today = DateTime.Today;
            foreach (var b in blocks.Skip(1))
            {
                var summary = ExtractIcsField(b, "SUMMARY");
                var dtStart = ParseIcsDate(ExtractIcsField(b, "DTSTART"));
                var dtEnd = ParseIcsDate(ExtractIcsField(b, "DTEND"));
                if (!string.IsNullOrWhiteSpace(summary) && dtStart.HasValue && dtStart.Value.Date >= today && dtStart.Value.Date <= today.AddDays(14))
                {
                    list.Add(new CalendarEventItem
                    {
                        Title = summary,
                        Start = dtStart.Value,
                        End = dtEnd ?? dtStart.Value.AddHours(1),
                        Source = "Google Calendar"
                    });
                }
            }
        }
        catch { }

        return list.OrderBy(e => e.Start).Take(16).ToList();
    }

    private static string ExtractIcsField(string block, string field)
    {
        foreach (var line in block.Split('\n'))
        {
            var l = line.Trim();
            if (l.StartsWith(field + ":", StringComparison.OrdinalIgnoreCase) ||
                l.StartsWith(field + ";", StringComparison.OrdinalIgnoreCase))
            {
                var idx = l.IndexOf(':');
                if (idx >= 0) return l[(idx + 1)..].Replace("\\,", ",").Replace("\\n", " ").Trim();
            }
        }
        return "";
    }

    private static DateTime? ParseIcsDate(string raw)
    {
        if (string.IsNullOrWhiteSpace(raw)) return null;
        string[] fmts = ["yyyyMMdd'T'HHmmss'Z'", "yyyyMMdd'T'HHmmss", "yyyyMMdd"];
        foreach (var fmt in fmts)
        {
            if (DateTime.TryParseExact(raw.Trim(), fmt, CultureInfo.InvariantCulture,
                raw.EndsWith('Z') ? DateTimeStyles.AssumeUniversal : DateTimeStyles.AssumeLocal, out var dt))
            {
                return dt.ToLocalTime();
            }
        }
        return null;
    }

    // ==================== 8. WINDOWS BUILT-IN OCR ====================
    public static async Task<string> RunWindowsOcrAsync(string imagePath)
    {
        if (!File.Exists(imagePath)) return "No image captured.";
        try
        {
            var escaped = imagePath.Replace("'", "''");
            var psScript = $@"
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
$null = [Windows.Media.Ocr.OcrEngine,Windows.Media.Ocr,ContentType=WindowsRuntime]
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {{ $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' }})[0]
Function Await($WinRtTask, $ResultType) {{
    $asTask = $asTaskGeneric.MakeGenericMethod($ResultType)
    $netTask = $asTask.Invoke($null, @($WinRtTask))
    $netTask.Wait(-1) | Out-Null
    $netTask.Result
}}
$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync('{escaped}')) ([Windows.Storage.StorageFile])
$stream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
$decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$bitmap = Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
if ($null -eq $engine) {{ Write-Output ''; exit 0 }}
$res = Await ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
Write-Output $res.Text
";
            var encoded = Convert.ToBase64String(Encoding.Unicode.GetBytes(psScript));
            var psi = new ProcessStartInfo("powershell.exe", $"-NoProfile -NonInteractive -WindowStyle Hidden -EncodedCommand {encoded}")
            {
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                UseShellExecute = false,
                CreateNoWindow = true
            };
            using var proc = Process.Start(psi);
            if (proc == null) return "Could not start Windows OCR.";
            var output = await proc.StandardOutput.ReadToEndAsync();
            await proc.WaitForExitAsync();
            var text = output.Trim();
            return string.IsNullOrWhiteSpace(text)
                ? "Snip saved to Shelf (no readable text found)."
                : text;
        }
        catch
        {
            return "Snip saved to Shelf (Windows OCR unavailable).";
        }
    }
}

public static class MathExpressionParser
{
    private static string _src = "";
    private static int _pos;

    public static double Evaluate(string expression)
    {
        _src = expression.Replace("×", "*").Replace("÷", "/").Replace(",", "").Trim();
        _pos = 0;
        double val = ParseAddSub();
        SkipSpaces();
        if (_pos < _src.Length) throw new FormatException("Unexpected token");
        return val;
    }

    private static void SkipSpaces()
    {
        while (_pos < _src.Length && char.IsWhiteSpace(_src[_pos])) _pos++;
    }

    private static double ParseAddSub()
    {
        double v = ParseMulDiv();
        while (true)
        {
            SkipSpaces();
            if (_pos < _src.Length && _src[_pos] == '+') { _pos++; v += ParseMulDiv(); }
            else if (_pos < _src.Length && _src[_pos] == '-') { _pos++; v -= ParseMulDiv(); }
            else break;
        }
        return v;
    }

    private static double ParseMulDiv()
    {
        double v = ParsePower();
        while (true)
        {
            SkipSpaces();
            if (_pos < _src.Length && _src[_pos] == '*') { _pos++; v *= ParsePower(); }
            else if (_pos < _src.Length && _src[_pos] == '/') { _pos++; v /= ParsePower(); }
            else if (_pos < _src.Length && _src[_pos] == '%') { _pos++; v %= ParsePower(); }
            else break;
        }
        return v;
    }

    private static double ParsePower()
    {
        double v = ParseUnary();
        SkipSpaces();
        if (_pos < _src.Length && _src[_pos] == '^')
        {
            _pos++;
            v = Math.Pow(v, ParsePower());
        }
        return v;
    }

    private static double ParseUnary()
    {
        SkipSpaces();
        if (_pos < _src.Length && _src[_pos] == '+') { _pos++; return ParseUnary(); }
        if (_pos < _src.Length && _src[_pos] == '-') { _pos++; return -ParseUnary(); }
        return ParsePrimary();
    }

    private static double ParsePrimary()
    {
        SkipSpaces();
        if (_pos >= _src.Length) throw new FormatException("Unexpected end");

        if (_src[_pos] == '(')
        {
            _pos++;
            double inner = ParseAddSub();
            SkipSpaces();
            if (_pos < _src.Length && _src[_pos] == ')') _pos++;
            return inner;
        }

        if (char.IsLetter(_src[_pos]))
        {
            int start = _pos;
            while (_pos < _src.Length && char.IsLetter(_src[_pos])) _pos++;
            var ident = _src[start.._pos].ToLowerInvariant();
            if (ident == "pi") return Math.PI;
            if (ident == "e") return Math.E;
            SkipSpaces();
            if (_pos < _src.Length && _src[_pos] == '(')
            {
                _pos++;
                double arg = ParseAddSub();
                SkipSpaces();
                if (_pos < _src.Length && _src[_pos] == ')') _pos++;
                return ident switch
                {
                    "sqrt" => Math.Sqrt(arg),
                    "abs" => Math.Abs(arg),
                    "round" => Math.Round(arg),
                    "sin" => Math.Sin(arg * Math.PI / 180.0),
                    "cos" => Math.Cos(arg * Math.PI / 180.0),
                    "log" => Math.Log10(arg),
                    _ => throw new FormatException("Unknown function")
                };
            }
            throw new FormatException("Unknown identifier");
        }

        int numStart = _pos;
        while (_pos < _src.Length && (char.IsDigit(_src[_pos]) || _src[_pos] == '.')) _pos++;
        if (numStart == _pos) throw new FormatException("Expected number");
        return double.Parse(_src[numStart.._pos], CultureInfo.InvariantCulture);
    }
}
