# dating-sim

Một thế giới 3D chibi nhỏ chỉ dành cho các cặp đôi.

- `backend/`: Rust (Axum + Tokio), PostgreSQL qua sqlx. Phiên đăng nhập là JWT trong cookie httpOnly.
- `frontend/`: Vite + React + TypeScript. Khi chạy dev, `/api` được proxy sang backend ở cổng 8080.

## Chạy trên máy (Windows)

Cần cài:
1. **Rust**: https://rustup.rs (trên Windows cần thêm "Desktop development with C++" của Visual Studio Build Tools; rustup sẽ hỏi).
2. **Node.js 22**.
3. **PostgreSQL 16**: dễ nhất là mở Docker Desktop rồi chạy `docker compose up -d` ở thư mục gốc. Hoặc cài PostgreSQL cho Windows và tạo user `dating` / mật khẩu `dating` / database `dating`.

Chạy backend:
```powershell
cd backend
copy .env.example .env   # rồi sửa JWT_SECRET thành một chuỗi ngẫu nhiên dài
cargo run                # tự chạy migration, nghe ở http://localhost:8080
```

Chạy frontend (cửa sổ terminal khác):
```powershell
cd frontend
npm install
npm run dev              # mở http://localhost:5173
```

Thử ghép đôi: mở thêm một cửa sổ ẩn danh, đăng ký tài khoản thứ hai, một bên tạo mã mời, bên kia nhập mã.

## Test

```powershell
cd backend
cargo test   # cần DATABASE_URL trỏ tới Postgres; user cần quyền CREATEDB
```

## API (bước 1)

| Method | Path | Mô tả |
|---|---|---|
| POST | `/api/auth/register` | `{email, password, display_name}` |
| POST | `/api/auth/login` | `{email, password}` |
| POST | `/api/auth/logout` | xoá cookie |
| GET | `/api/me` | user hiện tại và cặp đôi (nếu có) |
| GET/POST/DELETE | `/api/couple/invite` | xem / tạo mới / huỷ mã mời (8 ký tự, hết hạn sau 24 giờ) |
| POST | `/api/couple/join` | `{code}` ghép đôi bằng mã |
| PATCH | `/api/couple` | `{started_on}` ngày bắt đầu yêu |
| DELETE | `/api/couple` | tách cặp |
| GET | `/api/health` | 200 khi DB hoạt động |
