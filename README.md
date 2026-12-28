# LIBERTY STREET IV

**Game thế giới mở 3D góc nhìn NGƯỜI THỨ BA — viết hoàn toàn bằng Rust, biên dịch sang WebAssembly, render bằng WebGL2.**

Bản viết lại (rewrite) của *Liberty Street III*: toàn bộ engine, mô phỏng, đồ họa và HUD đã bỏ
JavaScript/Three.js và chuyển sang **Rust thuần** — không engine, không thư viện đồ họa, không
tài nguyên ảnh/âm thanh ngoài. Mọi texture, mọi mô hình, mọi pixel đều sinh ra từ code Rust.

Phong cách hình ảnh lấy cảm hứng từ **Grand Theft Auto III — Liberty City**
(tham chiếu: [FULL PHÁ ĐẢO GTA 3 VIỆT HÓA](https://www.youtube.com/watch?v=qqD5G2AL16o)):
trời xám nhiều mây, nhà gạch đỏ có thang thoát hiểm, đường tàu điện trên cao, cầu thép,
bến cảng có cần cẩu, đèn đường natri vàng, sương mù xa dày đặc và HUD kiểu GTA III.

---

## ▶ Chơi ngay

```bash
./launch.sh              # Linux/macOS  → http://localhost:8123/
launch.bat               # Windows      → http://localhost:8123/
# hoặc
python3 -m http.server 8123
```

`web/pkg/` đã chứa sẵn bản build WebAssembly, **không cần cài Rust để chơi**.
Chỉ cần mở `index.html` qua một HTTP server (trình duyệt chặn WASM khi dùng `file://`).

---

## 🔄 Điều gì đã thay đổi

| | Trước (legacy) | Bây giờ |
|---|---|---|
| Ngôn ngữ | JavaScript (ES5) | **Rust 2021** |
| Đồ họa | Three.js r128 | **WebGL2 / GLES3 + GLSL ES 3.00 viết tay** |
| Nguồn hình ảnh | texture thủ tục trong JS | **texture thủ tục trong Rust** (brick, concrete, asphalt, facade, water…) |
| Vị trí | `js/game.js` (9.257 dòng) | **`src/` — 16 module Rust** |
| Kiểm thử | 390 test Node | **78 test headless (`cargo test`)** |
| Bản đồ | Vice City (neon, pastel) | **Liberty City của GTA III** (xám, gạch đỏ, công nghiệp) |
| Bản cũ | — | giữ nguyên trong `legacy-js/` để đối chiếu |

### Bản đồ mới — Liberty City 768 × 768 m

Ba hòn đảo, hai con sông, sáu cây cầu:

```
   ┌───────────────┬─────┬─────────────┬─────┬───────────────┐
   │ SHORESIDE VALE│sông │   STAUNTON   │sông │    PORTLAND   │
   │  sân bay,     │  A  │   ISLAND     │  B  │  cảng, tàu    │
   │  nhà thấp tầng│     │ tháp kính,   │     │  điện trên    │
   │               │     │ công viên    │     │  cao, kho gạch│
   └───────────────┴─────┴─────────────┴─────┴───────────────┘
        cầu tại z = -256, 0, +256 (mỗi sông 3 cầu, vòm cao 4,5 m)
```

- **Portland** — nhà gạch đỏ 4–8 tầng có **thang thoát hiểm sắt**, kho thép, bến container
  nhiều màu, 4 cần cẩu giàn, cầu tàu gỗ, **đường tàu điện trên cao (El-Train)** + nhà ga.
- **Staunton Island** — **tháp kính** 15–30 tầng có dải đèn sáng về đêm, tòa nhà tầng đế bê tông,
  **công viên** có đài phun nước, cây xanh, ghế đá, đèn đường.
- **Shoreside Vale** — **sân bay Francis International**: đường băng 256 m có vạch kẻ,
  nhà ga kính, **tháp điều khiển** cao 34 m, nhà chứa máy bay, bồn nhiên liệu.
- **Công trường xây dựng** Portland: khung bê tông 4 tầng trần trụi, rào chắn cam-trắng, cần cẩu tháp.

### Đồ họa — pipeline MỚI viết tay bằng GLSL

| Hiệu ứng | Mô tả |
|---|---|
| **Bản đồ bóng đổ (shadow map)** | 2048², một hướng nắng, PCF 3×3, thiên lệch bóng theo hướng pháp tuyến, đi theo người chơi |
| **Trời động** | Sky dome nội suy theo 7 mốc thời gian trong ngày + **mây fbm 2 lớp** trôi, đĩa mặt trời/mặt trăng, quầng sáng |
| **Sương mù** | fog theo khoảng cách dạng mũ 1,5 — vệt sương xám đặc trưng của Liberty City |
| **Phản xạ ướt** | khi mưa/giông, mặt đường nhựa bóng lên nhờ specular Blinn-Phong |
| **Cửa sổ sáng về đêm** | mỗi loại mặt dựng có **texture mask riêng**; pass additive vẽ riêng nên ban ngày tắt, ban đêm sáng |
| **Đèn natri** | cột đèn, đèn pha xe, đèn phanh, biển quảng cáo, đèn cảnh sát nhấp nháy đỏ-xanh — tất cả trong một pass additive |
| **Nước** | mặt biển/sông có UV trôi + specular, nhìn thấy sóng chuyển động |
| **Ánh sáng mềm** | ánh sáng hemisphere (trời trên/đất dưới) + ánh nắng |
| **Xe hỏng** | thân xe tối dần theo % hư hại, khói, nổ, nổ dây chuyền |
| **Âm thanh** | WebAudio tổng hợp thủ tục (noise trắng qua low-pass + envelope, lớp tone), im lặng an toàn nếu trình duyệt chặn |

Màu sắc thay đổi theo **thời gian trong ngày (0–24h) và thời tiết** (nắng → nhiều mây → mưa → giông),
tất cả nội suy liên tục giữa các mốc: đêm sâu → rạng đông → sáng mờ → trưa xám → chiều ấm →
hoàng hôn cam-đỏ → đêm.

---

## 🎮 Điều khiển

| Phím | Hành động |
|---|---|
| **WASD** / mũi tên | di chuyển theo hướng camera (**←/→** sang đúng bên trên màn hình) |
| **Shift** | chạy |
| **Space** | nhảy (khi đang lái xe: **phanh tay**) |
| **Ctrl** | lăn né đòn (bất tử trong lúc lăn) |
| **C** / **Z** | ngồi / bò |
| **Chuột** | xoay camera (bấm vào canvas để khoá chuột) |
| **Chuột trái** | bắn / đấm |
| **Giữ chuột phải** | ngắm cận vai — hoặc **vào ống ngắm sniper** |
| **1…6** | Tay · Dao · 9MM · AK-47 · Lựu đạn · Sniper |
| **Q / E** | đổi vũ khí |
| **R** | nạp đạn |
| **F** | lên / xuống / cướp xe |
| **Lăn chuột** | zoom camera |
| **H** | ẩn / hiện HUD |
| **T** | đổi thời tiết |
| **Esc** | **bảng cài đặt / đổi phím** |
| **`** | **bảng cheat** (gõ lệnh + Enter) |
| **1–6** | chọn thẳng vũ khí (không đổi phím được) |

### 🎛 Đổi phím trong game

Bấm **Esc** → bảng **SETTINGS - CONTROLS** mở ra (cũng tạm dừng thế giới):

- **↑ / ↓** chọn hành động, **Enter** bắt đầu đổi phím, **bấm phím mới**, **Esc** huỷ.
- Có **RESET TO DEFAULTS** để trả về mặc định.
- Bảng lưu **tự động vào localStorage** (`liberty.bindings.v1`), mở lại game vẫn giữ.
- Đổi phím nào thì phím cũ **tự nhả** khỏi hành động khác để không bị trùng.

### 🎮 Bảng cheat

Bấm **`** (phím dấu huyền, cạnh số 1) để mở **CHEAT CONSOLE**. Gõ lệnh rồi **Enter**:

| Lệnh | Tác dụng |
|---|---|
| `health` | **đầy máu** (100) |
| `armor` | **đầy giáp** (100) |
| `reload` | **đầy súng và vũ khí** — mọi khẩu đầy băng + đạn dự trữ |
| `leavemealone` | **giảm truy nã** — xoá hết sao, cảnh sát thôi rượt |

Gõ sai → `UNKNOWN COMMAND`. `Esc` đóng bảng. Thế giới **tạm dừng** trong lúc gõ.
Phím mở bảng cũng đổi được trong Settings (mục **CHEAT CONSOLE**).

### 📱 Cảm ứng

**D-pad 4 nút ▲◀▶▼** ở góc dưới-trái + nút **FIRE** + nút **SET** (mở bảng cài đặt).
D-pad gọi thẳng *hành động* (không đi qua phím) nên **đổi phím bàn phím không làm hỏng
nút cảm ứng**.

---

## 🕹 Gameplay

- **Khoá mục tiêu**: giữ chuột phải để khoá, **Q / E** đổi mục tiêu; tam giác trên đầu chuyển xanh → đỏ.
- **BUSTED**: ở 1 sao cảnh sát áp sát để bắt; bị bắt sẽ mất hết súng đạn.
- **Pay 'n' Spray** (ô hồng trên radar): lái xe vào, $200 để sửa xe và xoá sao.
- **Tông người** bằng xe; hiện **WASTED / MISSION PASSED** giữa màn hình.
- **Thành phố sống**: ~72 dân đi lại (bỏ chạy khi có nổ súng), 16 cảnh sát tuần tra,
  18 côn đồ băng đảng có súng; xe cộ chạy theo **đồ thị đường** đúng làn phải, xe đỗ ven đường.
- **TÀI XẾ NPC NGỒI TRONG XE (roll back)**: mọi xe AI đều có **tài xế ngồi trong ca-bin, nhìn
  thấy xuyên qua kính** (kính xe giờ là vật liệu trong suốt). Cướp xe → tài xế **bị hất ra đường
  rồi bỏ chạy**; xe nổ → tài xế biến mất cùng xe.
- **BĂNG ĐẢNG TỰ ĐỘNG TẤN CÔNG (roll back)**: bước vào địa bàn cách côn đồ **14 m** là chúng
  **phát hiện → rượt → dừng lại ở 9 m rồi nổ súng** — **không cần có sao truy nã**. Ra xa 50 m
  thì chúng quay về địa bàn.
- **CẢNH SÁT ↔ BĂNG ĐẢNG ĐÁNH NHAU (roll back)**: cảnh sát đi tuần phát hiện côn đồ trong
  18 m là **rượt và bắn**; côn đồ **bắn trả** để giữ địa bàn — hai bên bắn nhau thật, có máu, có xác.
- **CẢNH SÁT NHẢY XUỐNG XE (roll back)**: xe tuần tra dừng lại gần bạn sẽ **thả tối đa 2 cảnh sát**
  xuống đường để truy đuổi.
- **Truy nã 1–5 sao**: nổ súng nơi công cộng → tăng sao → **xe cảnh sát LCPD / FBI** truy đuổi,
  cảnh sát xuống xe, bắn. Mức truy nã giảm dần khi không còn cảnh sát nào trong 45 m.
- **Chiến đấu**: auto-aim kiểu GTA (±12,6°), headshot, đạn bị tường chặn, nạp đạn có thời gian,
  lựu đạn nảy và nổ lan, **bắn từ trong xe**. Cảnh sát bắn 7–13 máu/viên, côn đồ 4–9 máu/viên,
  chính xác giảm dần theo khoảng cách; **ngồi trong xe thì đạn ăn vào thân xe, không ăn vào máu**.
- **HUD vũ khí / đạn dược**: tên vũ khí + `băng / dự trữ`, cảnh báo `RELOADING`.
- **TÂM NGẮM (reticle)**: cầm **súng hoặc bom** là hiện tâm ngắm; khi auto-aim bắt được mục tiêu
  (NPC / xe) thì tâm **khoá thẳng vào vị trí NPC** — khung 4 góc + vòng tròn nhấp nháy — và
  phát bắn đi đúng mục tiêu đó. Cầm tay không / dao thì không có tâm ngắm.
- **Camera lệch vai khi cầm súng**: camera dịch sang phải để nhân vật **không che tâm ngắm**
  nữa; tâm ngắm nằm trước nhân vật, không còn nằm sau lưng.
- **Vũ khí cầm trên tay**: nhân vật (và NPC có súng) giờ **cầm đúng khẩu đang dùng** —
  dao, súng lục, AK-47, lựu đạn, súng ngắm — mô hình gắn vào **bàn tay phải**, chĩa theo hướng
  nhìn và hạ nòng khi không ngắm.
- **GIÁP**: giờ **rơi ra từ xác địch** và **xuất hiện rải rác quanh thành phố** (luôn có ít nhất
  8 điểm tiếp tế giáp + máu), mỗi lần nhặt **+50 giáp**. Góc dưới-phải hiện **số giáp và số máu**.
- **Xe cộ**: 10 loại (sedan, taxi vàng, muscle, sport, van, pickup, truck, LCPD, FBI, ambulance),
  lái arcade có trôi bánh, thân xe nghiêng khi cua, nhún khi tăng/phanh, bánh quay theo tốc độ.
- **Lái xe đúng hướng**: vào xe là **camera tự vòng ra sau đuôi xe**, nên bấm **↑** là xe chạy
  tới (rời xa camera), **↓** là lùi, **←/→** rẽ trái/phải đúng chiều trên màn hình. Di chuột vẫn
  xoay camera tự do, thả chuột là camera bám lại sau xe.
- **Cầu đi được**: **cả đi bộ và lái xe đều lên cầu được** — mặt cầu được tính là đất liền
  (không phải mặt nước), xe bám theo độ vòm của cầu. Đèn đường trên cầu đã dời ra vỉa hè
  (trước đây cột đèn nằm giữa lòng đường, chắn ngang cầu).
- **Xe trúng đạn**: bạn **không mất máu** khi ngồi trong xe — đạn ăn vào thân xe, xe tối dần rồi **nổ**.
- **Nhiệm vụ luân phiên**: 🔫 *Dọn sạch băng đảng* → 🚗 *Lái xe tới điểm hẹn* → 📍 *Gặp liên lạc viên*,
  thưởng tiền + giáp + đạn, mục tiêu hiện trên radar.
- **Sinh tồn**: máu, giáp, tiền, pick-up rơi ra khi hạ đối thủ.
- **Âm thanh thủ tục (WebAudio)**: tiếng súng, súng ngắm, nổ, va chạm xe, đấm, bị thương, nhặt đồ,
  chuông hoàn thành nhiệm vụ — tất cả **tổng hợp từ noise + envelope ngay trong `src/web.rs`**,
  không có file âm thanh nào. Mô phỏng chỉ đẩy `Sound` cue vào hàng đợi, tầng nền tảng phát.

---

## 🏗 Kiến trúc mã nguồn

```
src/
├── math.rs        Vec3 / Mat4 / Aabb — đại số tuyến tính, va chạm, raycast 2D
├── rng.rs         mulberry32 + value-noise + fbm (tất định, tileable)
├── texture.rs     18 texture thủ tục RGBA8 + mask đèn cửa sổ
├── mesh.rs        MeshBuilder (quad / box / cylinder / sphere / beam), Batches
├── world/
│   ├── mod.rs     bố cục Liberty City: sông, cầu, đồ thị đường, truy vấn va chạm
│   └── gen.rs     sinh toàn bộ hình học tĩnh: đường, nhà, đèn, cầu, tàu điện, cảng, sân bay
├── prefab.rs      nhân vật & xe low-poly dựng lại mỗi frame (hoạt ảnh bake thẳng vào vertex)
├── game/
│   ├── mod.rs     Game: vòng lặp mô phỏng, camera, bắn, xe, cảnh sát, truy nã, HUD state
│   ├── entities.rs Player / Npc / Car / Projectile / Fx và vật lý từng thực thể
│   ├── combat.rs  bảng 6 vũ khí + sát thương nổ
│   └── mission.rs chuỗi nhiệm vụ
├── hud.rs         font pixel 5×7 nhúng sẵn + radar xoay + tiền/sao/máu/giáp
├── gfx/
│   ├── gl.rs      backend đồ họa: WebGL2 (wasm) **và** GLES3 (native) cùng một API
│   ├── shaders.rs 5 chương trình GLSL ES 3.00 (scene, glow, shadow, sky, hud)
│   └── mod.rs     renderer: shadow → sky → opaque → additive → HUD, bảng màu theo giờ
├── app.rs         nối mô phỏng ↔ renderer (dùng chung cho wasm và native)
├── web.rs         entry point wasm-bindgen (chỉ wasm)
└── native_main.rs renderer headless → PNG (chỉ native)
```

### Điểm đáng chú ý

- **Một renderer, hai nền tảng.** `gfx/gl.rs` bọc WebGL2 (trình duyệt) và GLES3 (native)
  sau cùng một tập hàm. Toàn bộ shader và code vẽ dùng chung — nên ảnh chụp native chính là
  ảnh mà trình duyệt sẽ vẽ.
- **Không có tài nguyên ngoài.** Không file ảnh, không file model, không font file.
  Texture sinh bằng value-noise/fbm trong Rust; font HUD là mảng bit 5×7 nhúng trong `hud.rs`.
- **Hình học động bake mỗi frame.** Người và xe không dùng ma trận model — chân tay, bánh xe,
  độ nghiêng thân được biến đổi và ghi thẳng vào một vertex buffer duy nhất mỗi frame,
  nên chỉ tốn 3 draw call cho toàn bộ sinh vật và xe cộ.
- **Tất cả tĩnh gộp thành batch theo material.** Thành phố là 16 batch (6 batch phát sáng),
  ~200.000 vertex, vẽ trong 16 draw call.

---

## ✅ Kiểm chứng

```bash
./build.sh test      # 78 test headless
./build.sh web       # build wasm → web/pkg/
./build.sh shots     # render 8 ảnh PNG bằng renderer thật (cần Mesa EGL)
```

**78 test** chạy bằng `cargo test --lib` (không cần GPU), bao gồm:

- đại số tuyến tính, ma trận nghịch đảo, phép chiếu, phát hiện va chạm AABB, raycast
- tính tất định và tính tileable của noise/fbm
- 18 texture dựng đúng kích thước, có biến thiên, mask cửa sổ sáng ban đêm hợp lý
- mesh: hướng pháp tuyến của hộp/đất, gộp batch theo material
- **sinh thành phố**: > 150 collider, > 100 nút đường, **đồ thị đường liên thông hoàn toàn**,
  điểm spawn không kẹt trong nhà, có cầu/tòa tháp/tàu điện, radar phủ kín bản đồ
- nhân vật cao 1,5–2,1 m, xe đúng kích thước công bố, ngân sách vertex trong hạn
- mô phỏng 240 frame ổn định (không NaN), đồng hồ chạy vòng 0–24h
- bắn tốn đạn + tăng truy nã, nạp đạn chuyển đạn từ băng dự trữ
- lên xe → xe chạy → xuống xe
- nổ làm thương NPC xung quanh
- bảng màu trời liên tục suốt 24 h (không nhảy màu), ban ngày sáng hơn ban đêm
- HUD: font phủ đủ ASCII 32–126, radar chỉ phát 1 quad, mọi thứ nằm trong màn hình

**Kiểm chứng hình ảnh thật.** `liberty-native` tạo context GLES3 headless qua Mesa EGL
(surfaceless, llvmpipe — không cần màn hình, không cần GPU), chạy chính pipeline render của game
rồi đọc pixel và ghi PNG. Đã render 8 cảnh: `street`, `dusk`, `night`, `portland`, `bridge`,
`docks`, `chase`, `aerial` — kiểm tra bằng phân tích ảnh (dải sáng tối, histogram, vùng HUD
đúng màu: tiền xanh `#5cdb57`, vũ khí trắng `#e6e0d6`, viền panel vàng `#c5a756`).

**WASM** đã được kiểm chứng instantiate được (nạp module trong Node: `wasm instantiated OK`,
đủ 14 phương thức `Liberty`), và mọi import JS đều phân giải được.

---

## 📸 Ảnh chụp

Tạo lại bằng `./build.sh shots` → `shots/*.png`.

| Cảnh | Nội dung |
|---|---|
| `street.png` | Phố Staunton 12:30, trời nhiều mây, nhìn dọc đại lộ |
| `dusk.png` | Hoàng hôn 19:36 trên đảo Staunton |
| `night.png` | Đêm 22:30 — cửa sổ sáng, đèn natri |
| `portland.png` | Portland 15:00 — gạch đỏ, thang thoát hiểm, tàu điện trên cao |
| `bridge.png` | Cầu Callahan 17:30 nhìn từ bờ Staunton |
| `docks.png` | Bến cảng 11:00 — container, cần cẩu giàn |
| `chase.png` | 20:30 mưa — lái xe, đường ướt bóng |
| `aerial.png` | 14:00 góc cao nhìn toàn thành phố |
| `driver.png` | Cận cảnh: **tài xế NPC ngồi sau kính xe** |
| `shootout.png` | 20:00 truy nã 3 sao: xe LCPD, cảnh sát bắn, tia đạn |
| `aim.png` | **Tâm ngắm khoá vào côn đồ** (khung 4 góc + vòng tròn) |
| `menu.png` | **Bảng cài đặt / đổi phím** trong game |

---

## ⚙ Yêu cầu hệ thống

- **Chơi**: trình duyệt hỗ trợ WebGL2 (Chrome/Edge/Firefox/Safari 15+), bật tăng tốc phần cứng.
- **Build**: Rust stable + target `wasm32-unknown-unknown` + `wasm-bindgen-cli` 0.2.130.
  ```bash
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  rustup target add wasm32-unknown-unknown
  cargo install wasm-bindgen-cli --version 0.2.130
  ./build.sh web
  ```
- **Ảnh chụp native** (không bắt buộc): Linux + Mesa EGL (`libEGL`, `libGLESv2`).
  ```bash
  EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 \
    ./target/release/liberty-native --out shots --all
  ```

---

## 📄 Giấy phép

MIT — xem `LICENSE`.
