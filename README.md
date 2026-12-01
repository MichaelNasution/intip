# Intip

Aplikasi desktop notch gratis dan open source untuk Windows (.NET 8 / WPF) yang menempel di bagian atas layar dan terbuka saat disentuh kursor atau diklik.

![Tampilan Intip](docs/preview.png)

## Unduh Aplikasi

File aplikasi siap pakai tersedia langsung di repositori ini:

- **[Unduh Intip.exe (Windows x64)](https://github.com/MichaelNasution/intip/raw/main/dist/Intip.exe)** atau lihat berkas di [dist/Intip.exe](dist/Intip.exe)

**Prasyarat menjalankan `Intip.exe`:**
- Windows 10 atau Windows 11 (64-bit)
- [.NET 8 Desktop Runtime](https://dotnet.microsoft.com/en-us/download/dotnet/8.0)

Untuk membuka jendela pengaturan langsung saat dijalankan, gunakan argumen:

```powershell
.\Intip.exe --settings
```

## Fitur

Seluruh halaman dapat dipilih dan diurutkan ulang melalui jendela **Pengaturan -> Pages** sehingga hanya fitur yang Anda pakai yang tampil di notch.

### Halaman Aktif Bawaan

- **Musik & Lirik**: kontrol putar/jeda, lagu sebelumnya/berikutnya, pengatur volume sistem, dan lirik tersinkronisasi dari LRCLIB dengan opsi pengaturan jeda waktu (`Off`, `0.3 s`, `0.6 s`, `1 s`).
- **Pomodoro**: pengatur waktu fokus dengan durasi `Focus`, `Short break`, dan `Long break` yang bisa disesuaikan.
- **Pengingat Minum (Water)**: pelacak target minum harian (`1.5 L` sampai `3.0 L`), ukuran gelas/botol, dan pengingat berkala.
- **To-Do**: daftar tugas harian dengan penanda prioritas dan opsi snooze pengingat (`5`, `10`, atau `15` menit).
- **File Shelf & Clipboard**: area drag-and-drop berkas sementara dan riwayat clipboard hingga 50 item lengkap dengan fitur pin serta opsi menyimpan riwayat setelah restart.

### Halaman Opsional (Aktifkan di Pengaturan -> Pages)

- **Today**: ringkasan sapaan harian, agenda berikutnya, dan sisa tugas hari ini.
- **Widgets**: 2 slot widget berdampingan yang bisa diisi dengan Cuaca (MET Norway), ringkasan minggu ini, jadwal sholat berikutnya, fokus hari ini, jam dunia, fase bulan, atau hitung mundur tanggal.
- **Kalender**: tampilan `Month` atau `Week` dengan pilihan awal hari Senin/Minggu serta sinkronisasi tautan iCal (`.ics`) seperti Google Calendar.
- **Jadwal Sholat**: perhitungan waktu sholat offline berbasis posisi matahari dengan pilihan metode perhitungan (`Kemenag`, `JAKIM`, `MUIS`, `MWL`, `ISNA`, `Egyptian`, `UmmAlQura`), pengingat tepat waktu atau 10 menit sebelumnya, serta opsi menjeda media saat waktu sholat tiba.
- **Tools**: kalkulator ekspresi matematika, konversi satuan panjang/berat/data/suhu, konversi mata uang (kurs langsung via ExchangeRate-API), terjemahan cepat (MyMemory), dan catatan singkat.

### Pintasan Global & Perilaku Layar

- `Ctrl + Alt + Space`: membuka panel Quick Tools (kalkulator, konversi satuan/mata uang, terjemahan).
- `Ctrl + Alt + T`: memilih area layar untuk menyalin teks menggunakan OCR bawaan Windows.
- **Gaya & Tampilan**: pilihan bentuk `Classic` (menempel di tepi atas layar) atau `Floating`, 4 tema (`Obsidian`, `Frosted Glass`, `Midnight`, `Warm Slate`), skala ukuran (`Auto`, `100%`, `115%`, `130%`, `150%`), mode Minimal Notch, opsi maskot kecil, cincin status (air minum, tugas selesai, atau baterai), auto-hide saat aplikasi fullscreen berjalan, serta pemilihan monitor.

## Menjalankan dan Membangun dari Source

**Prasyarat:**
- Windows 10 atau Windows 11
- [.NET 8 SDK](https://dotnet.microsoft.com/en-us/download/dotnet/8.0)

Jalankan perintah berikut dari folder `app/` (di dalam `app/` terdapat `global.json` yang mengarahkan build ke .NET 8 SDK):

```powershell
git clone https://github.com/MichaelNasution/intip.git
cd intip\app
dotnet run --project Intip.csproj
```

Untuk membangun ulang file executable tunggal di `dist/Intip.exe`:

```powershell
cd app
dotnet publish Intip.csproj -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -p:DebugType=none -p:DebugSymbols=false -o ..\dist
```

Jika Anda ingin membangun versi mandiri tanpa perlu memasang .NET 8 Desktop Runtime di komputer target, ubah `--self-contained false` menjadi `--self-contained true` (ukuran file hasil build akan jauh lebih besar).

## Struktur Proyek

```text
intip/
├── app/                # Source code C# (.NET 8 / WPF)
│   ├── Models/         # Model data dan penyimpanan state lokal
│   ├── Services/       # Utilitas matematika, cuaca, kurs, sholat, OCR, dan Win32 API
│   └── Views/          # Jendela Pengaturan dan overlay snip OCR
├── dist/               # File executable siap pakai (Intip.exe)
├── docs/               # Aset dokumentasi (preview.png)
├── CONTRIBUTING.md     # Panduan kontribusi open source
└── LICENSE             # Lisensi MIT
```

## Berkontribusi

Proyek ini terbuka untuk kontribusi publik. Anda dapat melakukan fork repositori ini, membuat perubahan di branch baru, lalu mengajukan Pull Request. Setiap Pull Request akan ditinjau dan disetujui terlebih dahulu oleh maintainer sebelum digabung ke branch `main`.

Baca panduan lengkapnya di [CONTRIBUTING.md](CONTRIBUTING.md).

## Lisensi

Dirilis di bawah lisensi MIT. Lihat berkas [LICENSE](LICENSE) untuk detail selengkapnya.
