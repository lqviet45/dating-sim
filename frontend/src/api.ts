export type Partner = { id: string; display_name: string }
export type Couple = { id: string; started_on: string | null; partner: Partner }
export type Me = {
  user: { id: string; email: string; display_name: string }
  couple: Couple | null
}
export type Invite = { code: string; expires_at: string }

export class ApiError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

// Backend messages are English; show Vietnamese for the ones users will hit.
const MESSAGES_VI: Record<string, string> = {
  'invalid email': 'Email không hợp lệ',
  'email already registered': 'Email này đã được đăng ký',
  'wrong email or password': 'Sai email hoặc mật khẩu',
  'password must be 8-128 characters': 'Mật khẩu cần từ 8 đến 128 ký tự',
  'display name must be 1-40 characters': 'Tên hiển thị cần từ 1 đến 40 ký tự',
  'invite code must be 8 characters': 'Mã mời gồm 8 ký tự',
  'invite code not found': 'Không tìm thấy mã mời',
  'invite code has expired': 'Mã mời đã hết hạn',
  "you can't use your own invite code": 'Bạn không thể dùng mã của chính mình',
  'you or your partner is already in a couple': 'Bạn hoặc người ấy đã ở trong một cặp',
  'you are already in a couple': 'Bạn đã ở trong một cặp',
  "start date can't be in the future": 'Ngày bắt đầu không thể ở tương lai',
}

async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  const res = await fetch(`/api${path}`, {
    method,
    credentials: 'same-origin',
    headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  if (!res.ok) {
    let message = 'Có lỗi xảy ra, thử lại sau nhé'
    try {
      const data = await res.json()
      if (typeof data.message === 'string') message = MESSAGES_VI[data.message] ?? data.message
    } catch {
      /* non-JSON error body */
    }
    throw new ApiError(res.status, message)
  }
  if (res.status === 204) return undefined as T
  return res.json() as Promise<T>
}

export const api = {
  me: () => request<Me>('GET', '/me'),
  register: (email: string, password: string, display_name: string) =>
    request<Me>('POST', '/auth/register', { email, password, display_name }),
  login: (email: string, password: string) => request<Me>('POST', '/auth/login', { email, password }),
  logout: () => request<void>('POST', '/auth/logout'),
  getInvite: () => request<Invite | null>('GET', '/couple/invite'),
  createInvite: () => request<Invite>('POST', '/couple/invite'),
  join: (code: string) => request<Me>('POST', '/couple/join', { code }),
  setStartedOn: (started_on: string | null) => request<Me>('PATCH', '/couple', { started_on }),
  leave: () => request<void>('DELETE', '/couple'),
}
