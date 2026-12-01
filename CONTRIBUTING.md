# Berkontribusi ke Intip

Terima kasih sudah tertarik ikut mengembangkan **Intip**. Proyek ini bersifat open source di bawah lisensi MIT, dan kontribusi dari publik diterima melalui **Pull Request** yang ditinjau serta disetujui oleh maintainer (`MichaelNasution`) sebelum digabung ke branch `main`.

## Alur Kontribusi

1. **Fork** repositori ini ke akun GitHub Anda.
2. **Clone** hasil fork dan buat branch baru untuk perubahan Anda:
   ```bash
   git clone https://github.com/<username-anda>/intip.git
   cd intip
   git checkout -b feat/nama-fitur-atau-perbaikan
   ```
3. **Jalankan dan uji perubahan** dari folder `app/` (di dalam `app/` terdapat `global.json` yang mengunci .NET 8 SDK):
   ```powershell
   cd app
   dotnet build Intip.csproj -c Release
   dotnet run --project Intip.csproj
   ```
4. **Commit** perubahan Anda dengan pesan yang jelas dan ringkas.
5. **Ajukan Pull Request** ke branch `main` di repositori `MichaelNasution/intip`. Sertakan penjelasan mengenai apa yang diubah dan alasan perubahannya.
6. Maintainer akan meninjau kode dan hasil pengujian Anda sebelum memberikan persetujuan (approval) dan melakukan merge.

## Melaporkan Bug atau Mengusulkan Fitur

Jika menemukan bug atau punya ide fitur baru, silakan buka **GitHub Issue** dengan menyertakan:
- Versi Windows yang digunakan
- Langkah-langkah untuk mereproduksi masalah (jika melaporkan bug)
- Cuplikan layar atau pesan error bila ada
