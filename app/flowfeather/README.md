# Flowfeather dashboard

Node.js 20 və ya daha yeni versiya lazımdır.

```bash
npm install
npm run dev
```

Brauzerdə terminalın göstərdiyi ünvan açılır, adətən http://localhost:5173.

`.env` faylında `VITE_USE_MOCK=true` olanda nümunə məlumat göstərilir, backend lazım deyil.

Öz Axum backend-in `http://localhost:14200` ünvanında işləyəndə `.env`-də yaz:

```
VITE_USE_MOCK=false
```

Sonra `npm run dev`-i yenidən başlat.
