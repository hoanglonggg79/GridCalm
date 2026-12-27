# GridCalm — Google OAuth trên Cloudflare Workers + D1

## Triển khai từ Dashboard

1. Tạo **D1 database** tên `gridcalm`. Trong Console của database, chạy nội dung `schema.sql` một lần (nếu giao diện chỉ cho chạy từng câu, chạy lần lượt từng câu kết thúc bằng `;`).
2. Tạo Worker, ví dụ `gridcalm-api`. Trong **Bindings → Add binding → D1 database**, đặt tên biến `DB`, chọn database vừa tạo.
3. Trong **Settings → Variables and Secrets**, thêm kiểu **Secret**, tên `GOOGLE_CLIENT_SECRET`, giá trị là secret của đúng OAuth Web client có ID ở đầu `worker.js`. Không dán secret vào mã nguồn.
4. **Edit code** → thay toàn bộ nội dung file mặc định bằng `worker.js` → **Deploy**. Không cần npm, build hay Wrangler.
5. Mở `https://<tên-worker>.<subdomain>.workers.dev/health`. Sao chép giá trị `redirect_uri` sang Google Auth Platform → Clients → Web application → **Authorized redirect URIs**. Không thêm `/` cuối đường dẫn. Dùng cùng một hostname khi gọi API. Để trống JavaScript origins.
6. Nếu ứng dụng Google ở chế độ Testing, thêm tài khoản thử nghiệm trong Audience khi cần. Chỉ yêu cầu `openid profile`. Google `sub` là định danh, không dùng email để ghép tài khoản.

## Thử bằng PowerShell trước khi nối game

Thay URL dòng đầu bằng Worker của bạn. Dùng PowerShell 7 hoặc Windows PowerShell với `Invoke-RestMethod`. Mã ghép nối có thể bắt đầu bằng số 0.

```powershell
$api = 'https://gridcalm.hoanglonggg79.workers.dev/'
$login = Invoke-RestMethod -Method Post -Uri "$api/auth/start"
Write-Host "Mã ghép nối: $($login.pairing_code)"
Start-Process $login.login_url
Read-Host 'Sau khi trình duyệt báo thành công, nhấn Enter tại đây'
$body = @{poll_token = $login.poll_token} | ConvertTo-Json
$session = Invoke-RestMethod -Method Post -Uri "$api/auth/poll" -ContentType 'application/json' -Body $body
if ($session.status -ne 'authenticated') { throw 'Chưa hoàn tất đăng nhập' }
$headers = @{Authorization = "Bearer $($session.access_token)"}
Invoke-RestMethod -Uri "$api/me" -Headers $headers | Select-Object -ExpandProperty user
Invoke-RestMethod -Method Post -Uri "$api/auth/logout" -Headers $headers
Remove-Variable login,body,session,headers
```

## Giao thức cho client Rust

- `POST /auth/start` không cần body → 201 `{login_url, pairing_code, poll_token, expires_in, interval}`. Hiện mã 6 chữ số, mở `login_url` bằng trình duyệt mặc định. Giữ `poll_token` riêng trong RAM. Thời hạn 5 phút, tối đa 5 lần nhập sai. Mỗi trình duyệt nên đăng nhập một phiên tại một thời điểm.
- `POST /auth/poll` JSON `{"poll_token":"..."}` mỗi `interval` giây (3 giây), chạy nền. 202: tiếp tục chờ; 403: huỷ/thất bại; 410: đã dùng/hết hạn. 200: nhận `access_token` **một lần**. Nếu mất phản hồi chứa token, đăng nhập lại.
- `GET /me` và `POST /auth/logout`: header `Authorization: Bearer <access_token>`. Phiên GridCalm có hạn 30 ngày, D1 chỉ giữ hash token. Lưu token phía Windows bằng Credential Manager. Nếu 401, xoá token và cho chơi khách. Logout thu hồi phiên hiện tại. Không lưu token Google.
- `/health` kiểm tra cấu hình và khả năng đọc bảng yêu cầu đăng nhập, không kiểm tra secret có được Google chấp nhận hay không. Nếu `redirect_uri_mismatch`, đối chiếu chính xác URL. Nếu `google_token` trong Worker logs, kiểm tra client ID/secret và redirect URI.

Kiểm thử cục bộ (Node.js 24+): `node --test server/worker.test.mjs` từ thư mục gốc. Test dùng SQLite trong RAM và phản hồi Google giả lập.
