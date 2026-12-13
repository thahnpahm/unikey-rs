<p align="center">
  <img src="assets/logo.svg" width="88" height="88" alt="UniKey-RS Logo">
</p>

# UniKey-RS

Bộ gõ tiếng Việt thuần Rust cho Windows, viết lại gọn nhẹ theo kiến trúc Win32 native (`windows-sys`), không cần runtime ngoài.

## Tải xuống ngay (Click là tải)

- **Bộ cài đặt Windows (khuyên dùng)**: [UniKey-RS-Setup-x64.exe](https://github.com/thahnpahm/unikey-rs/releases/latest/download/UniKey-RS-Setup-x64.exe)
  - Cài đặt cho tài khoản hiện tại (`%LOCALAPPDATA%\Programs\UniKey-RS`), **không hiện UAC hỏi quyền Admin**.
  - Hiển thị đầy đủ trong **Settings → Apps → Installed apps** và **Start Menu** (kèm trình gỡ cài đặt sạch sẽ).
- **Bản Portable (không cần cài)**: [UniKey-RS-Portable-x64.zip](https://github.com/thahnpahm/unikey-rs/releases/latest/download/UniKey-RS-Portable-x64.zip)
- Trang phát hành: [Releases](https://github.com/thahnpahm/unikey-rs/releases)

## Tính năng chính
- **Kiểu gõ**: Telex, VNI, Simple Telex.
- **Đặt dấu chuẩn**: Hỗ trợ đặt dấu kiểu mới (`hoà, thuý, khoẻ`) và kiểu cũ (`hòa, thúy, khỏe`), tự động dịch chuyển dấu khi gõ thêm ký tự (`hoà` + `n` → `hoàn`).
- **Kiểm tra chính tả & tự khôi phục từ tiếng Anh**: Giữ nguyên các từ tiếng Anh thông dụng (`class`, `window`, `user`, `from`, `software`, ...).
- **Hoàn tác nhanh**: Gõ lặp lại phím dấu (`aa`+`a` → `aa`, `as`+`s` → `as`, `dd`+`d` → `dd`, `w`+`w` → `w`).
- **Gõ tắt (Macro)**: Mở rộng từ viết tắt theo dấu phân tách từ, tự giữ kiểu chữ HOA / Title Case.
- **Chuyển mã Clipboard**: Bỏ dấu, CHỮ HOA, chữ thường, TCVN3 → Unicode, VNI Windows → Unicode.
- **System Tray & Phím tắt**: Biểu tượng khay hệ thống `V` (đỏ) / `E` (xanh) — click trái để chuyển nhanh `V`/`E`, click đúp để mở bảng điều khiển, phím tắt `Ctrl + Shift` hoặc `Alt + Z`, lưu cấu hình tại `%APPDATA%\unikey-rs\config.json`.
- **Tự động kiểm tra cập nhật**: Kiểm tra phiên bản mới từ GitHub Releases và hỗ trợ tải, cài đặt trực tiếp từ giao diện hoặc menu khay hệ thống.

## Gỡ cài đặt
Nếu cài bằng `UniKey-RS-Setup-x64.exe`, bạn có thể gỡ sạch tại **Settings → Apps → Installed apps → UniKey-RS → Uninstall** hoặc từ Start Menu (**Gỡ cài đặt UniKey-RS**).

## Biên dịch từ mã nguồn

```powershell
cargo test --offline
cargo build --release --offline
```

File thực thi sau khi build nằm tại `target\release\unikey-rs.exe`.

## Lưu ý về Windows SmartScreen & Chữ ký số
- Ứng dụng chạy với mức quyền chuẩn (`asInvoker`), cài đặt per-user và nhúng đầy đủ biểu tượng, manifest Windows 10/11, thông tin phiên bản PE.
- Nếu tải từ Internet về máy mới khi chưa gắn **Code Signing Certificate** từ CA tin cậy, Windows Defender SmartScreen có thể hiển thị cảnh báo *"Windows protected your PC"* cho các tệp `.exe` mới phát hành (chỉ biến mất hoàn toàn khi ký số qua CA như [SignPath.io](https://signpath.io/) miễn phí cho open-source hoặc Azure Trusted Signing).
- Workflow `.github/workflows/release.yml` đã tích hợp sẵn bước ký số tự động nếu bạn thêm secrets `WINDOWS_SIGN_PFX_BASE64` và `WINDOWS_SIGN_PFX_PASSWORD` trong GitHub Repository Settings.

## Lưu ý khi sử dụng
- **Tránh xung đột bộ gõ**: Nếu trên máy đang bật UniKey gốc (`UniKeyNT.exe`), hãy tạm chuyển sang `E` hoặc thoát UniKey gốc trước khi dùng UniKey-RS.
- **Cửa sổ chạy quyền Administrator**: Để gõ được vào cửa sổ chạy quyền Admin (PowerShell Admin, Task Manager), hãy chạy `unikey-rs.exe` bằng *Run as administrator*.
