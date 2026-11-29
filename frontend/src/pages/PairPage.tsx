import { useEffect, useState, type FormEvent } from 'react'
import { api, type Invite, type Me } from '../api'

const formatCode = (code: string) => `${code.slice(0, 4)}-${code.slice(4)}`

type Props = { me: Me; onPaired: (me: Me) => void; onLogout: () => void }

export default function PairPage({ me, onPaired, onLogout }: Props) {
  const [invite, setInvite] = useState<Invite | null>(null)
  const [code, setCode] = useState('')
  const [error, setError] = useState('')
  const [copied, setCopied] = useState(false)

  useEffect(() => {
    api.getInvite().then(setInvite).catch(() => {})
  }, [])

  // Until realtime lands in step 2, poll so the inviter notices when the partner joins.
  useEffect(() => {
    if (!invite) return
    const id = setInterval(async () => {
      try {
        const latest = await api.me()
        if (latest.couple) onPaired(latest)
      } catch {
        /* keep polling */
      }
    }, 3000)
    return () => clearInterval(id)
  }, [invite, onPaired])

  const createInvite = async () => {
    setError('')
    try {
      setInvite(await api.createInvite())
      setCopied(false)
    } catch (err) {
      setError((err as Error).message)
    }
  }

  const copy = async () => {
    if (!invite) return
    try {
      await navigator.clipboard.writeText(formatCode(invite.code))
      setCopied(true)
    } catch {
      /* clipboard blocked; the code is visible anyway */
    }
  }

  const join = async (e: FormEvent) => {
    e.preventDefault()
    setError('')
    try {
      onPaired(await api.join(code))
    } catch (err) {
      setError((err as Error).message)
    }
  }

  return (
    <main className="center">
      <div className="card">
        <h1>Chào {me.user.display_name}!</h1>
        <p className="muted">Ghép đôi với người ấy để vào thế giới của hai bạn.</p>

        <section>
          <h2>Gửi mã cho người ấy</h2>
          {invite ? (
            <>
              <div className="code">{formatCode(invite.code)}</div>
              <p className="muted small">
                Hết hạn lúc {new Date(invite.expires_at).toLocaleString('vi-VN')}. Đang chờ người ấy nhập mã...
              </p>
              <div className="row">
                <button onClick={copy}>{copied ? 'Đã sao chép' : 'Sao chép mã'}</button>
                <button className="secondary" onClick={createInvite}>
                  Tạo mã mới
                </button>
              </div>
            </>
          ) : (
            <button onClick={createInvite}>Tạo mã mời</button>
          )}
        </section>

        <div className="divider">hoặc</div>

        <form onSubmit={join}>
          <h2>Nhập mã của người ấy</h2>
          <input
            className="code-input"
            value={code}
            onChange={(e) => setCode(e.target.value.toUpperCase())}
            placeholder="ABCD-EFGH"
            maxLength={9}
            required
          />
          <button type="submit">Ghép đôi</button>
        </form>

        {error && <p className="error">{error}</p>}
        <button className="link" onClick={onLogout}>
          Đăng xuất
        </button>
      </div>
    </main>
  )
}
