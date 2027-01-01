# GridCalm — Google/Discord OAuth và liên kết tài khoản

Cloudflare Worker ES module + D1, triển khai từ Dashboard, không cần npm/Wrangler. Mỗi tài khoản GridCalm có một `user_id`, tối đa một Google và một Discord. Sau khi liên kết, cả hai cách đăng nhập trả về cùng tài khoản. Không tự ghép theo tên/email và chưa hỗ trợ gộp hai tài khoản đã tạo riêng, đổi identity hoặc gỡ liên kết.

**Phạm vi hiện tại:** backend có Google/Discord/link; client Rust vẫn chỉ có nút Google ở giữa menu. Nút Đăng nhập góc trên phải → hộp thoại Google/Discord, hồ sơ và nút liên kết là bước tiếp theo. Điểm/cài đặt vẫn lưu cục bộ, dùng chung trên máy; chưa đồng bộ tiến trình. Commit mã nguồn không tự deploy Worker hay migration.

## 1. Chuẩn bị D1

### Đã có database Google đang dùng

1. Trong Cloudflare → Storage & databases → D1 → database `gridcalm`, ghi lại mốc Time Travel/backup trước khi thay đổi.
2. Kiểm tra `PRAGMA table_info(login_requests);`. Nếu chưa có cột `provider`, chạy [migrations/0002_discord_linking.sql](migrations/0002_discord_linking.sql) **một lần**, trước khi deploy Worker mới. Nếu Dashboard chỉ nhận một câu lệnh, chạy lần lượt sáu câu `ALTER TABLE` theo thứ tự.
3. Nếu đã có một phần các cột do lần chạy bị gián đoạn, chỉ chạy các câu `ADD COLUMN` còn thiếu. Không chạy lại cả file khi đã đủ sáu cột.

Migration chỉ thêm cột vào yêu cầu đăng nhập; giữ nguyên `users`, `identities`, `sessions` và yêu cầu Google đang chờ. Giá trị mặc định của yêu cầu cũ là `google`/`login`. Client Google và Worker Google cũ vẫn hoạt động với schema đã nâng cấp. Không cần xoá database hay chạy lại schema để nâng cấp.

### Database mới hoàn toàn

Tạo D1 database tên `gridcalm`, chạy [schema.sql](schema.sql). **Không chạy thêm migration 0002** vì schema mới đã có các cột đó.

## 2. Tạo Discord OAuth application

1. Mở [Discord Developer Portal](https://discord.com/developers/applications), đăng nhập và chọn **New Application**, đặt tên **GridCalm** rồi tạo.
2. Vào **OAuth2**. Sao chép **Client ID** (cũng là Application ID của ứng dụng). Tại **Client Secret**, dùng **Reset Secret** nếu chưa có secret để sao chép. Secret này chỉ nhập vào Cloudflare, không đưa vào Rust, Git hay chat.
3. Trong **OAuth2 → Redirects**, chọn **Add Redirect**, nhập chính xác:

   ```text
   https://gridcalm.hoanglonggg79.workers.dev/auth/callback/discord
   ```

   Bấm **Save Changes**. Nếu hostname Worker khác, dùng hostname thực tế. Không thêm dấu `/` cuối. Sau khi deploy, `/health` cũng trả URL tại `providers.discord.redirect_uri` để đối chiếu.
4. Luồng này dùng OAuth2 **Authorization Code** của web application. Worker tự tạo URL có `response_type=code` và scope **`identify`**; không cần tự tạo URL bằng URL Generator. Nếu xem scope trong portal, chỉ chọn `identify`; không cần `email`, `guilds`, `bot`, quyền bot hay Privileged Gateway Intents.
5. Có thể bổ sung icon/mô tả ứng dụng để người chơi nhận ra GridCalm trên màn hình chấp thuận. Nếu portal hiện các tuỳ chọn cài app vào server, chúng không phải cấu hình cần thiết cho luồng đăng nhập này.

## 3. Cấu hình và deploy Worker

Trong Cloudflare → Workers & Pages → Worker đang dùng (hoặc tạo `gridcalm-api` nếu chưa có):

1. **Bindings → Add binding → D1 database**: tên biến **`DB`**, chọn database ở bước 1. Giữ binding cũ nếu đang hoạt động.
2. **Settings → Variables and Secrets**:

   | Tên | Loại | Giá trị |
   |---|---|---|
   | `GOOGLE_CLIENT_SECRET` | Secret | Giữ secret của Google Web client hiện tại |
   | `GOOGLE_CLIENT_ID` | Text, tuỳ chọn | Bỏ trống để dùng ID Google hiện có trong Worker; đặt nếu đổi OAuth client |
   | `DISCORD_CLIENT_ID` | Text | Client ID lấy từ Discord OAuth2 |
   | `DISCORD_CLIENT_SECRET` | Secret | Client Secret lấy từ Discord OAuth2 |

3. Sau migration, **Edit code** → thay nội dung module bằng [worker.js](worker.js) → **Deploy**. Không chỉnh các URL Google/Discord trong mã để thêm secret.
4. Mở `https://gridcalm.hoanglonggg79.workers.dev/health`. Kỳ vọng HTTP 200, `ok: true`, `providers.google.enabled: true`, `providers.discord.enabled: true` sau khi đủ biến. Trường `enabled` chỉ cho biết đã có cấu hình, chưa xác minh credentials được nhà cung cấp chấp nhận.
5. Google Auth Platform → Clients → OAuth **Web application** → Authorized redirect URIs phải chứa giá trị `providers.google.redirect_uri` (giữ nguyên `/auth/callback/google`). Để trống JavaScript origins. Nếu Google ở Testing, thêm tài khoản thử nghiệm trong Audience khi cần. Chỉ yêu cầu `openid profile`.

Chưa có biến Discord thì chỉ Discord trả 503 `provider_unavailable`; Google vẫn dùng được. `/me` và logout tiếp tục hoạt động ngay cả khi tạm thiếu secret OAuth. `/health` kiểm tra đủ cột schema; nếu chưa migration sẽ trả 500. Không trả secret/token trong health hay log.

## 4. Thử thật trước khi nối client

Dùng PowerShell với Worker đã deploy. Để giữ cùng tài khoản, **đăng nhập Google hiện có trước → liên kết Discord → thử đăng nhập Discord**. Đăng nhập Discord lần đầu khi chưa liên kết sẽ tạo tài khoản GridCalm mới; nếu đã tạo riêng, API trả xung đột khi liên kết, không tự gộp.

Ví dụ sau chỉ giữ token trong biến PowerShell của lần thử, không đọc hay thay phiên Windows Credential Manager của game. Khi trình duyệt hỏi mã, dùng mã vừa in trên terminal (không phải mã của game đang mở).

```powershell
$api = 'https://gridcalm.hoanglonggg79.workers.dev'

function Invoke-GridCalmPairing {
    param([string]$Provider, [string]$Intent = 'login', [string]$Token)
    $requestHeaders = @{}
    if ($Token) { $requestHeaders.Authorization = "Bearer $Token" }
    $payload = @{ provider = $Provider; intent = $Intent } | ConvertTo-Json
    $login = Invoke-RestMethod -Method Post -Uri "$api/auth/start" -Headers $requestHeaders -ContentType 'application/json' -Body $payload
    Write-Host "Mã ghép nối: $($login.pairing_code)"
    Start-Process $login.login_url
    Read-Host 'Nhập mã, chấp thuận trên trình duyệt rồi nhấn Enter tại đây' | Out-Null
    $pollBody = @{ poll_token = $login.poll_token } | ConvertTo-Json
    do {
        $result = Invoke-RestMethod -Method Post -Uri "$api/auth/poll" -Headers $requestHeaders -ContentType 'application/json' -Body $pollBody
        if ($result.status -eq 'pending') { Start-Sleep -Seconds $login.interval }
    } while ($result.status -eq 'pending')
    return $result
}

try {
    $googleSession = Invoke-GridCalmPairing -Provider google
    $googleHeaders = @{ Authorization = "Bearer $($googleSession.access_token)" }
    $before = (Invoke-RestMethod -Uri "$api/me" -Headers $googleHeaders).user
    $linked = Invoke-GridCalmPairing -Provider discord -Intent link -Token $googleSession.access_token
    if ($linked.status -ne 'linked') { throw 'Chưa liên kết thành công' }
    $after = (Invoke-RestMethod -Uri "$api/me" -Headers $googleHeaders).user
    $after | Select-Object id,display_name,providers

    $discordSession = Invoke-GridCalmPairing -Provider discord
    $discordHeaders = @{ Authorization = "Bearer $($discordSession.access_token)" }
    $viaDiscord = (Invoke-RestMethod -Uri "$api/me" -Headers $discordHeaders).user
    if ($before.id -ne $after.id -or $before.id -ne $viaDiscord.id) { throw 'Khác user_id' }
    Write-Host 'Google và Discord cùng user_id.'
} finally {
    foreach ($temporarySession in @($googleSession, $discordSession)) {
        if ($temporarySession.access_token) {
            Invoke-RestMethod -Method Post -Uri "$api/auth/logout" -Headers @{ Authorization = "Bearer $($temporarySession.access_token)" } | Out-Null
        }
    }
    Remove-Variable googleSession,discordSession,googleHeaders,discordHeaders,temporarySession -ErrorAction SilentlyContinue
}
```

Thao tác này liên kết tài khoản thật nếu thành công; logout chỉ kết thúc hai phiên thử, không gỡ liên kết. Có thể kiểm tra hai chiều bằng tài khoản thử nghiệm mới: đăng nhập Discord trước rồi liên kết Google.

## 5. Giao thức cho client Rust

### Khởi tạo

`POST /auth/start`, không body: giữ nguyên Google/login cho client cũ.

Body mới có `Content-Type: application/json`:

```json
{"provider":"discord","intent":"login"}
```

Để liên kết, dùng `intent: "link"` và header `Authorization: Bearer <GridCalm session>`. Người dùng đích luôn lấy từ phiên; không nhận `user_id` từ client. Cả hai provider đều dùng được cho login/link.

201 trả `{login_url, pairing_code, poll_token, expires_in, interval, provider, intent}`. Hiện mã sáu chữ số (giữ số 0 đầu), mở URL chính xác cùng origin API và đúng `/auth/<provider>?id=...`. Giữ `poll_token` trong RAM; không đưa vào URL. Thời hạn 5 phút, tối đa 5 lần nhập sai mã. Mỗi trình duyệt nên xử lý một yêu cầu mỗi lúc vì cookie callback dùng chung.

### Polling và hoàn tất liên kết

`POST /auth/poll`, JSON `{"poll_token":"..."}`, mỗi `interval` giây (3 giây). Với liên kết, **mọi lần poll phải kèm đúng Bearer session đã tạo yêu cầu**, kể cả khi phiên khác cũng thuộc cùng user.

| HTTP | Kết quả / hành vi |
|---|---|
| 202 | `{status:"pending"}`, tiếp tục chờ |
| 200 login | `{status:"authenticated",token_type:"Bearer",access_token,expires_in}`, nhận token một lần |
| 200 link | `{status:"linked",provider}`, đã gắn provider, giữ nguyên phiên đang dùng và gọi lại `/me` |
| 401 | Thiếu/sai/đã hết phiên gốc khi liên kết; dừng thao tác |
| 403 | `login_failed` hoặc `link_session_expired`; bắt đầu lại nếu cần |
| 409 | `identity_conflict`: provider identity thuộc user khác hoặc user hiện tại đã gắn identity khác cùng provider; yêu cầu đã tiêu thụ, không thay đổi liên kết nào |
| 410 | `expired_or_used`: hết hạn, đã huỷ hoặc đã dùng |

Callback liên kết trên trình duyệt chỉ ghi identity đang chờ, không tạo user/phiên mới và chưa gắn identity. Polling bằng phiên gốc còn hiệu lực mới thực hiện attach + kiểm tra kết quả + tiêu thụ yêu cầu trong một transaction. Đăng xuất/hết phiên/huỷ trước bước đó không thêm phương thức đăng nhập. Thử liên kết lại đúng identity đã thuộc user đó trả thành công, không tạo bản sao.

Nếu mất phản hồi login chứa token, đăng nhập lại. Nếu mất phản hồi link, gọi `/me` để xác nhận `user.providers` thay vì mặc định thất bại. Không thay phiên đang đăng nhập khi nhận kết quả link.

### Huỷ, hồ sơ, đăng xuất

- `POST /auth/cancel`: cùng JSON như poll; link cần đúng Bearer gốc. Trả `{status:"cancelled"}` khi đã xoá yêu cầu, hoặc 410 nếu không còn. Client cũ chỉ ngừng poll vẫn tương thích; yêu cầu tự hết hạn. API huỷ không thể hoàn tác thao tác đã hoàn tất trước đó.
- `GET /me`: Bearer token → `{user:{id,display_name,avatar_url,created_at,providers:["discord","google"]}}`; chỉ có provider thực sự đã liên kết. Client cũ bỏ qua trường mới.
- `POST /auth/logout`: Bearer token, thu hồi phiên hiện tại, không unlink. 200 kể cả token hợp lệ về định dạng đã bị thu hồi.
- Phiên GridCalm 30 ngày, D1 giữ hash token; Windows dùng Credential Manager. 401 khi kiểm tra phiên → bỏ token và cho chơi khách. Mạng lỗi → giữ phiên để thử lại.
- Liên kết giữ tên/avatar GridCalm hiện tại. Khi đăng nhập về sau, hồ sơ được cập nhật theo provider vừa dùng. Không lưu token Google/Discord hay refresh token, không yêu cầu email.

## 6. CI và xử lý lỗi

Theo [AGENTS.md](../AGENTS.md), chạy test trên GitHub Actions sau commit/push, không biên dịch Bevy trên máy cá nhân. Job **Google + Discord accounts · Worker + SQLite** dùng Node.js 24, chạy `node --test server/worker.test.mjs` với SQLite trong RAM và HTTP provider giả lập. Test bao phủ Google cũ, Discord, liên kết hai chiều, xung đột, phiên hết hạn/thu hồi, huỷ, callback/provider binding và migration. Test giả lập không thay nghiệm thu OAuth thật sau deploy.

- `redirect_uri_mismatch` / redirect Discord không hợp lệ: đối chiếu chính xác URL từ `/health` với portal.
- `provider_unavailable`: kiểm tra ID/secret tương ứng, không cần thay provider còn lại.
- Logs `google_provider_token` / `discord_provider_token`: kiểm tra client ID/secret, redirect URI và code còn hiệu lực. Không ghi/dán token hay secret để debug.
- `identity_conflict`: quay lại tài khoản đang sở hữu identity; chưa có API merge/unlink. Đừng xoá identity trong D1 để ép liên kết.
- Nếu Worker mới gặp sự cố, có thể deploy lại Worker Google cũ trên schema đã nâng cấp; giữ các cột mới và dữ liệu tài khoản. Chỉ báo test pass khi run CI tương ứng xanh; OAuth production cần thử thật riêng.
