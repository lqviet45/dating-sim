import { useEffect, useState } from 'react'
import { api, ApiError, type Me } from './api'
import AuthPage from './pages/AuthPage'
import PairPage from './pages/PairPage'
import HomePage from './pages/HomePage'

export default function App() {
  const [me, setMe] = useState<Me | null | undefined>(undefined)
  const [loadError, setLoadError] = useState(false)

  const refresh = async () => {
    try {
      setMe(await api.me())
      setLoadError(false)
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) setMe(null)
      else setLoadError(true)
    }
  }

  useEffect(() => {
    refresh()
  }, [])

  const logout = async () => {
    await api.logout()
    setMe(null)
  }

  if (loadError)
    return (
      <main className="center">
        <div className="card">
          <p>Không kết nối được máy chủ.</p>
          <button onClick={refresh}>Thử lại</button>
        </div>
      </main>
    )
  if (me === undefined) return <main className="center">Đang tải...</main>
  if (me === null) return <AuthPage onAuthed={setMe} />
  if (!me.couple) return <PairPage me={me} onPaired={setMe} onLogout={logout} />
  return <HomePage me={me} onChange={setMe} onLeft={refresh} onLogout={logout} />
}
