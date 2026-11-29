import { useState } from 'react'
import { api, type Me } from '../api'

type Props = { me: Me; onChange: (me: Me) => void; onLeft: () => void; onLogout: () => void }

function daysSince(date: string) {
  const start = new Date(`${date}T00:00:00`)
  const today = new Date()
  today.setHours(0, 0, 0, 0)
  return Math.round((today.getTime() - start.getTime()) / 86_400_000)
}

export default function HomePage({ me, onChange, onLeft, onLogout }: Props) {
  const couple = me.couple!
  const [error, setError] = useState('')

  const setDate = async (value: string) => {
    setError('')
    try {
      onChange(await api.setStartedOn(value || null))
    } catch (err) {
      setError((err as Error).message)
    }
  }

  const leave = async () => {
    if (!window.confirm(`Bạn chắc chắn muốn tách cặp với ${couple.partner.display_name}?`)) return
    await api.leave()
    onLeft()
  }

  return (
    <main className="center">
      <div className="card">
        <h1>
          {me.user.display_name} <span className="heart">♥</span> {couple.partner.display_name}
        </h1>
        {couple.started_on ? (
          <p className="days">
            Bên nhau <strong>{daysSince(couple.started_on)}</strong> ngày
          </p>
        ) : (
          <p className="muted">Chọn ngày hai bạn bắt đầu yêu nhau để đếm ngày nhé.</p>
        )}
        <label>
          Ngày bắt đầu
          <input
            type="date"
            value={couple.started_on ?? ''}
            max={new Date().toISOString().slice(0, 10)}
            onChange={(e) => setDate(e.target.value)}
          />
        </label>
        {error && <p className="error">{error}</p>}

        <div className="placeholder">Thế giới 3D của hai bạn sắp ra mắt ✨</div>

        <div className="row">
          <button className="secondary" onClick={onLogout}>
            Đăng xuất
          </button>
          <button className="danger" onClick={leave}>
            Tách cặp
          </button>
        </div>
      </div>
    </main>
  )
}
