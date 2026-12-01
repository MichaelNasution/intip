using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using WpfPoint = System.Windows.Point;

namespace NotchFlow.Views;

public partial class SnipOverlayWindow : Window
{
    private WpfPoint _start;
    private bool _dragging;

    public string? CapturedImagePath { get; private set; }

    public SnipOverlayWindow()
    {
        InitializeComponent();
        Left = SystemParameters.VirtualScreenLeft;
        Top = SystemParameters.VirtualScreenTop;
        Width = SystemParameters.VirtualScreenWidth;
        Height = SystemParameters.VirtualScreenHeight;
    }

    private void Window_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key == Key.Escape)
        {
            DialogResult = false;
            Close();
        }
    }

    private void Canvas_MouseDown(object sender, MouseButtonEventArgs e)
    {
        _start = e.GetPosition(SelectionCanvas);
        _dragging = true;
        SelectionRect.Visibility = Visibility.Visible;
        Canvas.SetLeft(SelectionRect, _start.X);
        Canvas.SetTop(SelectionRect, _start.Y);
        SelectionRect.Width = 0;
        SelectionRect.Height = 0;
        CaptureMouse();
    }

    private void Canvas_MouseMove(object sender, System.Windows.Input.MouseEventArgs e)
    {
        if (!_dragging) return;
        var cur = e.GetPosition(SelectionCanvas);
        double x = Math.Min(_start.X, cur.X);
        double y = Math.Min(_start.Y, cur.Y);
        double w = Math.Abs(cur.X - _start.X);
        double h = Math.Abs(cur.Y - _start.Y);
        Canvas.SetLeft(SelectionRect, x);
        Canvas.SetTop(SelectionRect, y);
        SelectionRect.Width = w;
        SelectionRect.Height = h;
    }

    private void Canvas_MouseUp(object sender, MouseButtonEventArgs e)
    {
        if (!_dragging) return;
        _dragging = false;
        ReleaseMouseCapture();

        var cur = e.GetPosition(SelectionCanvas);
        double x = Math.Min(_start.X, cur.X);
        double y = Math.Min(_start.Y, cur.Y);
        double w = Math.Abs(cur.X - _start.X);
        double h = Math.Abs(cur.Y - _start.Y);

        if (w < 12 || h < 12)
        {
            DialogResult = false;
            Close();
            return;
        }

        var dpi = VisualTreeHelper.GetDpi(this);
        int px = (int)Math.Round((Left + x) * dpi.DpiScaleX);
        int py = (int)Math.Round((Top + y) * dpi.DpiScaleY);
        int pw = Math.Max(1, (int)Math.Round(w * dpi.DpiScaleX));
        int ph = Math.Max(1, (int)Math.Round(h * dpi.DpiScaleY));

        Hide();
        Thread.Sleep(60);

        try
        {
            var dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "NotchFlow", "Snips");
            Directory.CreateDirectory(dir);
            var outPath = Path.Combine(dir, $"snip-{DateTime.Now:yyyyMMdd-HHmmss}.png");

            using var bmp = new Bitmap(pw, ph, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
            using (var g = Graphics.FromImage(bmp))
            {
                g.CopyFromScreen(px, py, 0, 0, new System.Drawing.Size(pw, ph), CopyPixelOperation.SourceCopy);
            }
            bmp.Save(outPath, ImageFormat.Png);
            CapturedImagePath = outPath;
            DialogResult = true;
        }
        catch
        {
            DialogResult = false;
        }

        Close();
    }
}
