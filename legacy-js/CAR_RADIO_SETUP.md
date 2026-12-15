# Thay nhạc radio khi ngồi trong xe

Project đã được sửa trong `js/game.js`.

## Cần thêm file nhạc
1. Đặt file MP3 mà bạn có quyền sử dụng tại `assets/audio/car-radio.mp3`.
2. Chạy game bằng `launch.bat` hoặc `launch.sh`.
3. Nhấn `F` để vào xe: nhạc bắt đầu và lặp lại.
4. Nhấn `F` để xuống xe: nhạc fade-out rồi dừng.
5. Khi mở menu pause, radio được giảm âm; đóng menu sẽ tăng âm lại.

## Link YouTube
Game không phát trực tiếp URL `youtube.com/watch?...` như một file nhạc.
Nếu bạn muốn đúng bản nhạc từ video, hãy lấy file từ nguồn được chủ sở hữu
cung cấp hoặc sử dụng bản được cấp phép, rồi đặt tên `car-radio.mp3`.
Không đổi URL YouTube thành `.mp3`; đó không phải đường dẫn file audio.

## Nếu bạn muốn thay định dạng
Trong `js/game.js`, tìm:
`new Audio('assets/audio/car-radio.mp3')`
rồi sửa thành đường dẫn file tương ứng, ví dụ:
`new Audio('assets/audio/car-radio.ogg')`
Đặt file OGG đúng vào thư mục đó.
