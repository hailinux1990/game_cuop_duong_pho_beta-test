# game_cuop_duong_pho_beta-test
**LIBERTY STREET III (GTA III Big Update)** — game thế giới mở **3D góc nhìn NGƯỜI THỨ BA** kiểu **Grand Theft Auto III (Liberty City)** chạy trực tiếp trên nền web (WebGL, thuần Three.js r128, không cần cài đặt hay bundler).

▶ Chơi ngay: mở `index.html` trực tiếp, hoặc `python3 -m http.server 8123` rồi truy cập http://127.0.0.1:8123/ (bật WebGL + tăng tốc phần cứng).

## 🔥 BIG UPDATE — LIBERTY STREET III (Phong cách GTA III toàn diện)
Toàn bộ nhân vật, thành phố, phương tiện, vũ khí, HUD và gameplay 3D đã được nâng cấp sâu theo phong cách **GTA III (Liberty City)**:

### 🧥 Nhân vật chính & NPC phong cách GTA III
- **Nhân vật chính lấy cảm hứng Claude**: áo khoác da đen cổ bẻ kèm khóa kéo, áo thun tối màu bên trong, **quần túi hộp rằn ri xanh rêu (camo cargo pants)**, giày sneaker chuẩn dáng (đã sửa hoàn toàn lỗi đế giày nổi bên hông và tối ưu tỷ lệ vai/tay/chân đầy đặn).
- **Đầy đủ 6 vũ khí 3D cầm tay**: Nắm đấm (`1`), Dao (`2`), Súng lục (`3`), AK-47 (`4`), Bom (`5`) và **Súng ngắm Sniper Rifle (`6`)** hoàn toàn mới với nòng dài + ống ngắm quang học 3D.
- **Kẻ địch băng đảng & cảnh sát LCPD**: mặc đồ đường phố Liberty City, trên đầu kẻ địch có **tam giác mục tiêu màu xanh dương lộn ngược xoay tròn** (`targetTri`) cực kỳ dễ nhận diện khi giao tranh giống GTA III.

### 🏙️ Cảnh quan Liberty City & 3 công trình biểu tượng GTA III
- **Bảng màu Liberty City (Chiều u ám 15:10)**: bầu trời xám nhiều mây, không khí công nghiệp cổ điển, nhà gạch đỏ có **thang thoát hiểm sắt (fire escapes)**, mặt đường nhựa tối có **vạch vàng đôi giữa đường** và **vạch sang đường trắng zebra** rõ nét tại mọi ngã tư (đã sửa triệt để lỗi backface culling khiến vạch đường cũ bị ẩn và lỗi pháp tuyến bó vỉa hè/cột đèn bị đen).
- **Gara `EDDIE'S USED BOILER SUPPLY CO. INC. · PAY 'N' SPRAY`**: nằm ngay cạnh điểm xuất phát với cửa cuốn công nghiệp, biển hiệu đọc rõ và **vòng tròn sáng xanh dương xoay tròn** trước cửa — lái xe vào vòng xanh để **sửa sạch xe, đổi màu sơn mới và xóa toàn bộ sao truy nã** kèm hiệu ứng phun sơn!
- **Công trường bê tông xây dở 4 tầng**: khung cột bê tông trần, các tầng sàn lộ khung, cọc tiêu an toàn cam và là địa bàn tuần tra của băng đảng.
- **Đường tàu điện trên cao (Elevated L-Train)**: hệ thống cầu cạn thép chạy dọc đại lộ lớn với **đoàn tàu điện 3 toa di chuyển liên tục** ngang thành phố.

### 🚗 Phương tiện & vật lý lái xe GTA III
- **Diablo Flame Muscle Car**: xe cơ bắp đen bóng sơn **họa tiết lửa đỏ-vàng dọc sườn**, cụm **động cơ V8 crôm lồi trên nắp capo**, ống xả đôi — đỗ sẵn ngay cạnh Gara Eddie để cướp xe (`F`) hoặc triệu hồi bằng cheat `flamecar`.
- **Panel Van tím đen** & **Box Truck thùng kín**: bổ sung vào đội xe 34 chiếc lưu thông khắp đại lộ Liberty City.
- **Phanh tay Drift (`SPACE` khi lái xe)**: lết đuôi drift tốc độ cao kèm **khói lốp sau trắng** dày đặc, tiếng rít lốp và **thân xe nghiêng/nhún chân thực** (`roll`/`pitch`) khi cua gấp, tăng tốc hoặc phanh.

### 🎯 Vũ khí Sniper Scope góc nhìn thứ nhất & HUD GTA III
- **Súng ngắm Sniper Rifle (phím `6`, 20 viên đạn)**: giữ **Chuột phải** để chuyển thẳng vào **ống ngắm góc nhìn thứ nhất toàn màn hình** phong cách GTA III (tâm ngắm xanh lá, vạch đo khoảng cách, chấm đỏ chính giữa), **lăn chuột để zoom 2.2× – 7.8×**, bắn cực chính xác theo tâm kính ngắm.
- **Chớp nòng sao vàng rực** khi bắn súng lục / AK-47 và hệ thống **tiền mặt `$`** (`+$150` mỗi tên băng đảng bị hạ, `+$1,500` mỗi nhiệm vụ hoàn thành).
- **HUD Liberty Street III** chuẩn màu vàng hổ phách + tiền xanh lá, hỗ trợ **phím `H` ẩn/hiện HUD** gọn gàng và **mã cheat mở rộng** (gõ trực tiếp hoặc nhấn `~`): `health`, `armor`, `reload`, `sniper`, `flamecar`, `clearwanted`, `cash`.

## 🎨 Bản đại tu đồ họa kiểu UNITY 3D (thay đổi TOÀN BỘ cảnh game)
Toàn bộ môi trường, nhân vật và phương tiện đã được xây lại từ đầu với pipeline đồ họa hiện đại. Đợt nâng cấp 2 đẩy độ chân thực lên cao: **người thật, xe thật, cá mập thật, thành phố vật liệu thật**; đợt **OPEN WORLD GTA STYLE** bổ sung cảnh đêm, băng đảng có súng, nhảy/lăn né/ngồi/bò và hệ thống nhiệm vụ.

### 🧍 NGƯỜI THẬT (đợt nâng cấp 4 — mặt người kiểu Gangstar Vegas)
- **Đầu tỷ lệ thật** (nhỏ lại, cổ dài) + **mặt vẽ trực tiếp lên đầu cầu**: hốc mắt trũng, sống mũi + lỗ mũi, **đôi môi hồng**, má ửng, chân mày — mỗi tông da có mặt riêng
- **Tóc có sợi thật** (texture từng lọn tóc), mắt tròng màu + lòng đen 3D chồng lên hốc mắt, vai tròn, hông tròn
- Biểu cảm vẫn chạy trên mặt: cười, nói, cười lớn, khóc có nước mắt, tức giận, sợ hãi

### 🧍 NGƯỜI THẬT (đợt nâng cấp 2)
- **Da có texture** (đốm sáng/tối mịn) mọi tông da; **tay áo + cẳng tay trần** như người thật; **mắt có tròng màu** (nâu/xanh dương/xanh lá) + lòng đen; lông mày theo màu tóc
- **Quần áo vải dệt**: áo có nếp gấp + sợi dệt (cloth), quần **denim vân chéo**, áo in hoa nhiệt đới / sọc / kẻ plaid; giày thể thao có **đế trắng**
- Mũ cảnh sát có băng đen + phù hiệu vàng, bao súng + túi đựng; tóc búi; tai; xương hàm
### 🚗 XE CỘ THẬT
- Thân xe **bo tròn bằng ExtrudeGeometry** (vát cạnh), **vòm chắn bùn 4 bánh**, capo/cốp dốc, kính lái **ngả sau**, kính hông, kính hậu, **kính phản chiếu**, gương trên trụ, ăng-ten, ống xả
- **Lốp có vân hoa lốp** (texture), **mâm hợp kim 5 căm**, đèn pha tròn phát sáng, đèn hậu đỏ, lưới tản nhiệt + viền crôm
### 🦈 CÁ MẬP THẬT
- Dáng **cá mập trắng lớn**: thân thủy động + mõm nhọn + cuống đuôi, **vây lưng cong vút**, vây lưng sau, **vây ngực/bụng/hậu môn**, **đuôi lưỡi liềm** vẫy khi bơi, **khe mang**, mắt, miệng, **bụng trắng** (countershading)
### 🏙️ THÀNH PHỐ THẬT
- Mặt dựng **gạch xây** (khu đông bắc) / **bê tông có vết ố + mạch panel** (các khu còn lại); **cửa sổ có rèm** khi lên đèn; biển hiệu cửa hàng có **chữ đọc được** (HOTEL, CAFE, 24H, SHOP, BAR, FOOD)
- Đường **nhựa asphalt** có vết nứt + vá, vỉa hè **khe co giãn**, **cỏ có ngọn lá**, **cát có hạt**, mái nhà **sỏi**
- **Nước có sóng lăn thật** (vertex waves) trên biển + sông, kèm texture sóng cuộn

| Hạng mục | Nội dung mới |
|---|---|
| 🖥️ Pipeline render kiểu Unity | Linear→**sRGB**, **ACES Filmic tone mapping**, **bóng đổ mềm PCFSoft** (1024/2048), vật liệu **PBR MeshStandardMaterial** (roughness/metalness), camera bóng đổ **bám theo người chơi** |
| 🏙️ Thành phố | Tòa nhà có **mặt dựng 128px**: ô cửa kính có khung, **cửa sổ phát sáng về đêm (emissiveMap)**, tầng trệt **cửa hàng mái hiên sọc + kính phản chiếu**, lan can mái, máy lạnh/bồn nước/ăng-ten, **tháp kính curtain-wall** ở lõi đô thị; 4 khu màu riêng |
| 🚦 Đường phố | Vỉa hè có **bó vỉa nổi**, vạch kẻ đường + **vạch sang đường zebra** tại mọi ngã tư (gộp thành 1 draw call), **đèn đường hàng loạt** phát sáng về đêm, ghế công viên, trạm xe buýt, trụ cứu hỏa, biển quảng cáo |
| 🌳 Thiên nhiên | Cọ cong trái dừa (neon), cây lá xanh + cây tùng (modern), công viên cỏ, cồn cát bãi biển |
| 🌊 Nước | Biển + sông dùng **vật liệu nước động** (texture sóng cuộn, phản chiếu ánh nắng), bờ kè đá, trụ cầu + giàn chắn cầu |
| ☀️ Bầu trời | Sky dome gradient theo **phong cách × thời điểm** (sáng/chiều/tối), mây bông xốp 3D, mặt trời/mặt trăng/stars |
| 🚗 Xe cộ | **Sedan, sport (cánh gió), SUV, taxi (biển phát sáng), xe cảnh sát (đèn chớp xanh-đỏ)** — chassis, kính cabin, nóc, cột, cản, lưới tản nhiệt, biển số, **đèn pha/đèn hậu phát sáng**, gương chiếu hậu, **mâm crôm + vỏ xe quay**; tài xế ngồi trong xe; cửa mở/đóng khi lên xuống |
| 🧍 Người đi đường | Humanoid chi tiết: đầu + **tai + hàm + mắt trắng/đồng tử/lông mày/mũi/miệng**, thân có cổ áo, tay 2 khớp (cánh tay + cẳng tay), chân 2 khớp, giày; **tóc ngắn/dài/búi/hói, mũ lưỡi trai, mũ cảnh sát**, kính râm, dây chuyền, huy hiệu, bao súng; áo **hoa nhiệt đới / sọc / kẻ plaid** (texture thủ tục), váy nữ; đổ bóng thật từ thân/đầu |
| 🧔 Nhân vật chính | Khuôn mặt 3D chi tiết (2 mắt + lông mày + mũi + miệng), trang phục đổi theo phong cách: áo sọc hiện đại (UNITY CITY) / áo hoa Tommy (VICE CITY neon) / áo khoác tối màu (GTA NIGHT); đủ vũ khí cầm tay phải: nắm đấm, dao, súng lục, AK-47, bom |
| 🛥️ Phương tiện sông | Thuyền máy: mũi nhọn, boong, cabin kính, lan can, máy đuôi — chạy 2 chiều dưới cầu, **gặp hero dưới nước thì phanh dừng lại rồi quay đầu rẽ sang nơi khác** |
| 🗺️ Minimap | **Bản đồ thành phố RỘNG (300×300)** ở góc phải kiểu map GTA IV: toàn cảnh 4 khu phố tô màu riêng + **tên khu** (KHU BÊ TÔNG · KHU GẠCH · PHỐ CỔ · TRUNG TÂM), công viên, sông + cầu, bãi biển, la bàn; tự đổi màu theo phong cách đồ họa đang chọn; **mũi tên hero trên map di chuyển theo nhân vật và luôn xoay đúng hướng di chuyển** (đi bộ theo hướng nhìn, lái xe theo hướng mũi xe) |
| 🍹 Quán bar bãi biển | Sàn gỗ mở mặt trước trên bờ cát phía bắc: **sàn nhảy phát sáng**, quầy rượu + chai + ghế, **đèn disco xoay màu + cầu gương quay**, biển **BAR** neon, nhạc đập khi tới gần — **12 người nhảy** trong đó có **gái đẹp bikini**; **gái bikini đi dạo bờ biển** quanh đảo |
| 🏢 3 quán bar trong nhà | **DISCO · CLUB · BAR** nằm hẳn trong tòa nhà giữa phố: căn phòng thật có **cửa đi vào được** (tường chặn, cửa thông), sàn nhảy kẻ ô phát sáng, quầy rượu + chai + ghế đẩu, **đèn disco + cầu gương quay + neon tường**, cửa kính phát sáng về đêm, mái tự trong suốt cho camera, nhạc đập khi hero vào; mỗi bar **6 khách (4 gái nhảy bikini gợi cảm + 2 dân chơi)**; **giết sạch toàn bộ khách trong bar → ~10 giây sau một lớp khách mới xuất hiện** (hồi sinh tại chỗ, dân số thành phố không đổi) |

### 🎭 NPC SỐNG ĐỘNG KIỂU GANGSTAR VEGAS (đợt nâng cấp 3)
- Mỗi người đi đường có **tâm trạng riêng**: bình thản, vui vẻ (cười tươi), **nói chuyện (miệng cử động)** , **cười lớn (ngửa đầu)** , **khóc (nước mắt chảy xuống má + vai run nức nở)** , tức giận (cau mày), sợ hãi (mắt mở to khi bị thương/chạy trốn)
- **Bong bóng cảm xúc emoji** 😊💬😂😭😠😱 nổi trên đầu người gần bạn + âm thanh cười/khóc cảnh cáo
- Dân công sở **mặc vest + cà vạt**, cảnh sát đội mũ băng đen + phù hiệu; **biển quảng cáo phát sáng về đêm** như đại lộ Vegas

## 🎭 3 phong cách đồ họa (Cài đặt → Phong cách đồ họa)
- **UNITY CITY (hiện đại)** — thành phố bê tông/kính ban ngày xanh trong, cây xanh, ánh sáng tự nhiên.
- **VICE CITY (neon)** — hoàng hôn cam-hồng, nhà pastel, **biển hiệu neon phát sáng** trên phố và nóc nhà chọc trời, hàng cọ bãi biển.
- **GTA NIGHT (thành phố về đêm)** — phong cách của prototype *Open World GTA Style*: bầu trời xanh đêm sâu, trăng + sao, đường phố tối với **biển hiệu neon, cửa sổ lên đèn, đèn đường rực rỡ, đèn pha xe**. Game mở đầu lúc 21:30 tối.
Chuyển phong cách bất cứ lúc nào — cả thế giới dựng lại, **giữ nguyên toàn bộ NPC, xe, hero và tiến trình trận đấu**.

## 🕹️ Bản cập nhật OPEN WORLD GTA STYLE (cảnh + NPC + gameplay giống game mẫu)
- **Thành phố về đêm**: trời đêm xanh thẫm, trăng sáng, sao lấp lánh, sương mù tối sâu — đúng chất video prototype; mở game là đã thấy cảnh đêm
- **Băng đảng côn đồ (12 tên, có súng)**: 3 bãi địa bàn, tên côn đồ mặc đồ đen đội mũ lưỡi trai đeo kính râm, **phát hiện → rượt đuổi → đứng bắn súng lục** vào người chơi, chấm đỏ trên minimap
- **Di chuyển đầy đủ như game mẫu**: **SPACE nhảy**, **CTRL lăn né đòn** (bất tử trong lúc lăn + lướt nhanh), **C ngồi**, **Z bò sát đất** (camera hạ theo tư thế)
- **Đổi vũ khí Q/E** (xoay vòng 5 slot), **F lên/xuống/trộm xe** (như phím Action của game mẫu), **V** camera sau lưng
- **HỆ THỐNG NHIỆM VỤ** (phím **M** xem bảng nhiệm vụ): luân phiên **🔫 Dọn dẹp băng đảng** (tiêu diệt N tên) → **🚗 Lấy xe hàng** (trộm xe được đánh dấu rồi lái vào vòng tròn giao hàng) → **📍 Điểm hẹn** (tới vòng tròn vàng); hoàn thành nhận thưởng **đạn / giáp / máu**
- **Dẫn đường rõ ràng — không bao giờ bí nhiệm vụ**: vòng tròn vàng + **đường kẻ + mũi tên vàng trên minimap** luôn chỉ thẳng vào mục tiêu (màn hình chính giữ sạch, không có mũi tên 3D nổi); nhiệm vụ diệt băng đảng **vạch sáng bám theo tên côn đồ SỐNG gần nhất**, HUD hiện **đã hạ X/N · còn M tên**, băng đảng **tự nhận tiếp viện** khi thiếu mục tiêu hoặc bị quét sạch; nhiệm vụ lấy xe/điểm hẹn hiện **khoảng cách còn lại (m)** trên HUD

## 🕹️ Bản cập nhật: LAN CAN CẦU · CẢNH SÁT ĐÁNH BĂNG ĐẢNG · XE TRÚNG ĐẠN
- **Lan can cầu là tường thật (cảnh sát + mọi NPC)**: ai đi lên cầu, tới **lan can** là **dừng lại ngay** — không bao giờ đi xuyên/đi quá lan can rơi xuống sông; sau đó **đổi hướng đi men theo mặt cầu** (đi qua cầu đúng làn) để tới mục tiêu. Cảnh sát rượt bạn, côn đồ hay dân đi dạo đều bị luật này giữ trên mặt cầu, dù mục tiêu của họ nằm ở bên kia lan can.
- **CẢNH SÁT ĐỤNG BĂNG ĐẢNG → TRUY ĐUỔI & ĐÁNH NHAU**: cảnh sát đi tuần **phát hiện côn đồ có súng trong tầm 18 m là rượt theo**, dừng ở cự ly bắn và **nổ súng**; tới sát thì **lao vào ăn thua đủ**; **băng đảng bắn trả** (đứng giữ chân địa bàn, chỉ ló ra vài mét rồi nả đạn) — **hai bên bắn nhau/đánh nhau thật**, có máu, có chết, có xác, có tiếng súng + tia đạn. Mỗi cảnh sát chỉ bị tối đa 2 tên côn đồ cùng lúc vây; cảnh sát ngã xuống thì **ca sau vào thay** (~60 s), côn đồ ngã xuống thì **địa bàn có tên mới** (~30 s) nên thành phố không bao giờ vắng cảnh sát hay sạch băng đảng.
- **BỊ CẢNH SÁT BẮN KHI ĐANG Ở TRONG Ô TÔ**: bạn **không mất máu** — mọi viên đạn của cảnh sát (và của băng đảng) **ăn vào thân xe**: tóe lửa, **bốc khói càng lúc càng dày**, tốc độ xe tụt dần, HUD báo **“XE HỎNG x% · XE SẮP NỔ!”** — tới 6 điểm thân vỏ là **XE NỔ TUNG**, bạn bị hất văng ra ngoài (mất 55 máu do vụ nổ, không phải do đạn). Muốn sống: **F để nhảy ra lấy xe khác** hoặc **bắn trả lại cảnh sát** ngay từ trong xe (drive-by).
- Xe cũng **hỏng dần theo đạn của bạn**: mỗi khẩu quy đổi ra cùng **6 điểm thân vỏ** — súng lục 1 điểm/viên (6 phát nổ), AK-47 2 điểm/viên (3 phát nổ), đạn cảnh sát/băng đảng 0,5 điểm/viên.
- Nhiệm vụ **Dọn dẹp băng đảng** chỉ tính những tên **bạn hạ** — cuộc chiến cảnh sát ↔ băng đảng trong thành phố không tự hoàn thành hợp đồng của bạn.

## File
- **index.html** — giao diện: MENU chính (BẮT ĐẦU · CÀI ĐẶT · GIỚI THIỆU), menu tạm dừng, **bảng NHIỆM VỤ (M)**; HUD máu/giáp, sao truy nã, vũ khí 5 slot, đạn, **mục tiêu nhiệm vụ**, minimap, đồng hồ GMT+7 + nhãn SÁNG/CHIỀU/TỐI + thời tiết, đồng hồ tốc độ khi lái xe, WASTED, bảng lệnh cheat (phím ~)
- **js/game.js** — toàn bộ logic + đồ họa (thuần Three.js r128, ~7.000 dòng, không tài nguyên ngoài)
- **lib/three.min.js** — engine Three.js r128 (bản local)
- **tests/smoke.test.cjs** — **390 test headless** (Node, không cần GPU): `node tests/smoke.test.cjs`
- **tests/browser-smoke.html** — harness kiểm tra game trong trình duyệt thật (stub WebGL)
- **tests/mesh_count.cjs** — đếm mesh/vertex/material để kiểm soát hiệu năng

## Kiểm chứng
- `node --check js/game.js` — cú pháp hợp lệ
- `node tests/smoke.test.cjs` — **390/390 PASS**, gồm toàn bộ 375 test gốc và 15 test mới cho bản Big Update GTA III (Sniper Rifle & Scope góc nhìn thứ nhất, Gara Eddie Pay 'n' Spray sửa xe & xóa truy nã, Công trường 4 tầng, Tàu điện L-Train chạy dọc cầu cạn, Diablo Flame Car / Panel Van / Box Truck, tam giác mục tiêu xanh trên đầu băng đảng, hệ thống tiền `$`, cheat mới `sniper`/`flamecar`/`clearwanted`/`cash`).
- Đã kiểm chứng render WebGL 3D thực tế bằng Chromium SwiftShader ở độ phân giải 1280×720 với **0 lỗi console / 0 pageerror**.

## Điều khiển (Open World GTA Style)
**WASD / mũi tên** di chuyển theo hướng camera · **SHIFT** chạy · **SPACE** nhảy (hoặc **phanh tay Drift** khi lái xe) · **CTRL** lăn né đòn · **C** ngồi · **Z** bò · **CHUỘT** xoay camera (click để khoá) · **CLICK TRÁI** bắn/đánh · **GIỮ CHUỘT PHẢI** ngắm cận vai (hoặc mở **Sniper Scope góc nhìn thứ nhất** khi cầm Sniper) · **LĂN CHUỘT** zoom camera / zoom ống ngắm Sniper · **Q / E** đổi vũ khí · **1·2·3·4·5·6** chọn vũ khí (tay/dao/súng lục/AK-47/BOM/SNIPER) · **R** nạp đạn · **V** camera sau lưng · **F** lên/xuống/trộm xe · **M** xem nhiệm vụ · **H** ẩn/hiện HUD · **ESC** menu tạm dừng · **~** bảng cheat (`health` / `armor` / `reload` / `sniper` / `flamecar` / `clearwanted` / `cash`) · **T** đổi thời tiết · **G** đổi giờ ngẫu nhiên · cảm ứng: joystick trái + kéo phải xoay camera, chạm nhanh để bắn
- **Nhìn mặt nhân vật**: đứng yên, nhân vật chính tự xoay người đối diện camera — xoay camera xung quanh để ngắm mặt/mắt/body từ mọi góc; người đi đường liếc nhìn bạn khi tới gần
- **Đâm xe**: lái xe tốc độ cao đâm vào xe khác → **kính vỡ văng mảnh**, xe bị đâm **dừng lại**, **bốc khói vài giây rồi NỔ** (nổ dây chuyền lan sang xe gần)
- **Giao thông thật**: mọi xe là **khối đặc** — không xe nào chui xuyên xe khác; xe AI **phanh xếp hàng sau xe phía trước** và **vòng tránh** xe chắn đường; **người đi bộ không đi xuyên được ô tô** (đi vòng); tất cả xe chạy đúng **làn phải**
- **NPC đi đứng tự nhiên**: xoay người **mượt mà** (không quay ngoắt), **tăng/giảm tốc từ từ**, **nhún nhẹ theo nhịp bước**, thân lắc nhẹ khi đi; đứng yên thì **nhìn quanh quét mắt** thay vì đơ cứng; bị xe chắn thì **tự chuyển hướng** thay vì đứng ỳ

## Gameplay (tóm tắt)
Thế giới mở 385×385 m: 4 cụm đô thị cao tầng, sông + cầu nâng 1,5 m, bãi biển; **159 NPC** (80 dân + 24 cảnh sát + 8 người bơi + **12 côn đồ băng đảng có súng** + 12 người nhảy quán bar + 5 gái bikini dạo biển + **18 khách trong 3 quán bar trong nhà**), 34 xe (26 dân + 8 xe cảnh sát), 11 thuyền, 15 cá mập (12 canh cầu + 3 tuần biển); truy nã 1–5 sao với xe cảnh sát truy đuổi + cảnh sát nhảy xuống bắn; trộm xe có tài xế (bị đẩy ra bỏ chạy); bắn xe nổ + nổ dây chuyền; bom nổ (slot 5) parabol + nổ dây chuyền; auto-aim ±12,6°, headshot, đạn bị tường chặn; nạp đạn có thời gian; giáp; **nhảy, lăn né (miễn thương), ngồi, bò**; bơi sông/biển + cá mập cắn (bơi xuyên gầm cầu được, cá mập rượt theo dưới gầm cầu); tàu thủy gặp người chơi dưới nước thì dừng lại rồi rẽ sang nơi khác; bắn từ trong xe (drive-by); **nhiệm vụ liên hoàn (dọn băng đảng / lấy xe hàng / điểm hẹn) với phần thưởng**; thời tiết nắng→mây→mưa→giông (chớp, sấm); mở game lúc 21:30 tối, giờ chạy liên tục + đồng hồ GMT+7; âm thanh thủ tục WebAudio.

## Chạy thử nhanh
```bash
# Ubuntu/Linux
python3 -m http.server 8123        # rồi mở http://127.0.0.1:8123/
# Windows
python -m http.server 8123
```
