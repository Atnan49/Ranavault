# Prosedur Cadangan & Pemulihan PostgreSQL (Ranavault)

Dokumen ini mencatat prosedur cadangan harian dan pemulihan database Ranavault untuk produksi (Laravel Cloud) serta verifikasi otomatis lokal/CI.

## 1. Cadangan Bawaan Produksi (Laravel Cloud Serverless Postgres 19)

- **Tier `Dev`:** Point-in-Time Recovery (PITR) bawaan **1 hari**.
- **Tier `Prod`:** Point-in-Time Recovery (PITR) bawaan **7 hari** (wajib aktif sebelum rilis jual V2).
- **Pemulihan PITR di dashboard Laravel Cloud:**
  1. Buka cluster database `ranavault` di Laravel Cloud.
  2. Pilih menu **Backups / Restore**.
  3. Pilih titik waktu pemulihan (timestamp UTC) dan arahkan ke database baru untuk verifikasi terlebih dahulu sebelum mengganti `DATABASE_URL`.
  4. Jalankan `/var/www/bin/ranavault db:backup-verify` pada database hasil pulihan untuk memastikan jumlah baris dan relasi FK utuh.

## 2. Cadangan Harian Eksternal (Linux / CI)

Simpan cadangan terpisah di luar server utama menggunakan `pg_dump` dan uji pemulihan berkala memakai `pg_restore`:

```bash
# Ekspor harian format custom terkompresi
pg_dump --format=custom --no-owner --no-acl "$DATABASE_URL" -f "ranavault-$(date -u +%F).dump"

# Uji pulih ke database kosong terpisah (jangan menimpa produksi langsung)
pg_restore --no-owner --no-acl --clean --if-exists -d "$VERIFY_DATABASE_URL" "ranavault-YYYY-MM-DD.dump"
```

## 3. Verifikasi Otomatis Lokal & Cloud (`db:backup-verify`)

Paket biner portabel PostgreSQL 17.12 Windows di mesin lokal tidak menyertakan `pg_dump.exe`, sehingga verifikasi ekspor-pulih lokal (dan uji cepat di tab **Commands** Laravel Cloud) dijalankan lewat perintah bawaan:

```bash
ranavault db:backup-verify
```

Perintah tersebut mengekspor 11 tabel inti (`users`, `social_accounts`, `organizations`, `organization_members`, `organization_invitations`, `brand_kits`, `events`, `categories`, `registrations`, `payments`, `activity_logs`) dari satu transaksi `REPEATABLE READ READ ONLY` di memori (tanpa menulis data sensitif ke direktori sementara OS), memulihkannya ke skema PostgreSQL terisolasi ber-UUID `restore_verify_<uuid>`, membandingkan jumlah baris dan integritas seluruh relasi FK utama, lalu menghapus skema sementara tersebut.
