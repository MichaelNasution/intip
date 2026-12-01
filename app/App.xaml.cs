using System.Windows;

namespace NotchFlow;

public partial class App : System.Windows.Application
{
    public static string? ScreenshotPath { get; private set; }
    public static bool OpenSettingsOnLaunch { get; private set; }

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        for (int i = 0; i < e.Args.Length; i++)
        {
            var arg = e.Args[i];
            if (arg.Equals("--screenshot", StringComparison.OrdinalIgnoreCase) && i + 1 < e.Args.Length)
            {
                ScreenshotPath = e.Args[i + 1];
                i++;
            }
            else if (arg.StartsWith("--screenshot=", StringComparison.OrdinalIgnoreCase))
            {
                ScreenshotPath = arg["--screenshot=".Length..].Trim('"');
            }
            else if (arg.Equals("--settings", StringComparison.OrdinalIgnoreCase))
            {
                OpenSettingsOnLaunch = true;
            }
        }

        var main = new MainWindow(ScreenshotPath, OpenSettingsOnLaunch);
        MainWindow = main;
        main.Show();
    }
}
