<p align="center">
  <img src="assets/logo.svg" alt="donglaog2p" width="520">
</p>

<p align="center">
  <a href="https://github.com/DongLaoAI/donglaog2p/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/DongLaoAI/donglaog2p/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://pypi.org/project/donglaog2p/"><img alt="PyPI" src="https://img.shields.io/pypi/v/donglaog2p"></a>
  <a href="LICENSE"><img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-blue"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Tiếng Việt</b></p>

**donglaog2p** chuyển văn bản tiếng Việt, tiếng Anh và văn bản pha trộn hai thứ tiếng thành âm vị, làm phần tiền xử lý cho mô hình
chuyển văn bản thành giọng nói (TTS). Thư viện đọc số, ngày tháng, tiền tệ, đơn vị, số điện thoại, URL và từ viết tắt theo ngôn ngữ của
các từ xung quanh, xác định ngôn ngữ của từng từ, và trả về chuỗi âm vị thuộc một bộ ký hiệu đóng.

- **Song ngữ và văn bản pha trộn.** Tiếng Việt, tiếng Anh và câu trộn cả hai trong một lần gọi.
- **Hai nửa độc lập.** `normalize` (nặng: nhận dạng mẫu, xác định ngôn ngữ, đọc số thành chữ) và `convert` (chỉ tra bảng), nên có thể
  chuẩn hóa một lần rồi chuyển đổi nhiều lần, hoặc chạy hai nửa trên hai máy khác nhau.
- **Nhanh.** Lõi C và Rust tùy chọn, xử lý danh sách song song bằng `workers=`: khoảng 45.000 văn bản/giây trên một lõi CPU và khoảng
  180.000 văn bản/giây trên 48 lõi với các dòng web tiếng Việt ([docs/SPEED.md](docs/SPEED.md)). Kết quả giống hệt khi có và không có lõi.
- **Dự đoán được.** Bộ âm vị đóng, không bao giờ có chữ số, mỗi token có nguồn gốc, kết quả xác định, chuỗi phiên bản định danh dữ liệu và tùy chọn.
- **Không bắt buộc phụ thuộc nào.** PyTorch chỉ cần cho mô hình tiếng Anh tùy chọn (từ ngoài từ điển).

## Cài đặt

```bash
pip install donglaog2p
```

Hoặc với [uv](https://docs.astral.sh/uv/):

```bash
uv add donglaog2p                        # trong một dự án
uv pip install donglaog2p                # vào môi trường hiện tại
uvx donglaog2p "Xin chào, hello 123"     # chạy dòng lệnh không cần cài
```

Bản wheel cho Linux đã kèm lõi C và Rust. Nền tảng khác, hoặc bản dựng không có trình biên dịch, dùng mã Python thuần cho kết quả giống
nhau nhưng chậm hơn. Từ mã nguồn: `pip install -e .` (hoặc `uv sync`), rồi `python -m donglaog2p.native build` để dựng các lõi ([docs/NATIVE.md](docs/NATIVE.md)).
Cần Python 3.10 trở lên.

## Bắt đầu nhanh

```python
from donglaog2p import G2P

g2p = G2P()

result = g2p.phonemize("Mã OTP của bạn là 123456, hiệu lực đến 10:30.")
result.to_string()      # chuỗi token âm vị, dấu `|` giữa các từ
result.normalized()     # văn bản đã được đọc thành chữ
result.guessed()        # các token không tra được trong từ điển (nên thêm vào từ điển người dùng)

g2p.phones(["Xin chào", "Tôi muốn go to the market"])       # danh sách vào, danh sách ra
g2p.phones(texts, workers=0)                                  # dùng mọi lõi CPU

tagged = g2p.normalize(texts, workers=0)    # nửa thứ nhất: "Tôi muốn <en>go to the market</en> ..."
g2p.convert(tagged, workers=0)              # nửa thứ hai: chỉ tra bảng
```

```bash
python -m donglaog2p "Tôi muốn go to the market lúc 3:30 pm."
python -m donglaog2p --normalize "Giá 100.000đ ngày 5/10"
cat lines.txt | python -m donglaog2p --workers 0 > phones.txt
```

## Lõi native (Rust và C)

- **Rust** chạy nửa thứ nhất (`normalize`), **C** chạy nửa thứ hai (`convert`) trên từ điển nhị phân ánh xạ vào bộ nhớ. Cả hai tùy chọn,
  và luôn cho kết quả giống hệt mã Python (mã Python là bản chuẩn và là phương án dự phòng).
- Văn bản có ký tự lõi không đọc giống Python (chữ Cyrillic, dấu rời, thẻ `<sub>`/`<phoneme>`, từ điển người dùng, khôi phục dấu) tự chuyển
  sang Python. Bản dựng cũ so với mã nguồn bị phát hiện qua dấu vân tay và bị bỏ qua.
- Từ mã nguồn: `python -m donglaog2p.native build` (cần `cc`, và `cargo` nếu muốn lõi Rust); `python -m donglaog2p.native info` cho biết lõi nào dùng được.
  `G2P.native_status` cho biết lõi nào đang chạy, `native=False` tắt chúng. Chi tiết: [docs/NATIVE.md](docs/NATIVE.md).

## Bảo đảm của đầu ra

- **Bộ ký hiệu đóng.** Mọi âm vị là một token của `donglaog2p.VOCAB`.
- **Không bao giờ có chữ số.** Số được đọc thành chữ trước khi tới âm vị; sáu thanh điệu là sáu token riêng.
- **Cấu trúc rõ ràng.** `|` ngăn cách các từ, `·` ngăn cách âm tiết khi được yêu cầu.
- **Nguồn gốc.** Mỗi token có `source` (`user`, `lexicon`, `rule`, `spell`, `fallback`...) và `span` trỏ vào văn bản gốc.
- **Không mất gì trong im lặng.** Ký tự không có quy tắc nào đọc được nằm trong `result.dropped`.
- **Xác định.** Cùng đầu vào và cấu hình thì cùng đầu ra.

## Thẻ trong văn bản

```
<en>go to the market</en>   <vi>go</vi>       ép ngôn ngữ của các từ bên trong
<spell>OTP</spell>                              đọc từng chữ cái
<sub alias="ô tê pê">OTP</sub>                  đọc theo bí danh
<phoneme ph="k a ˧">ca</phoneme>                nhập âm vị bằng tay (được kiểm tra với bộ ký hiệu)
```

## Từ điển người dùng

Dùng cho tên thương hiệu, tên riêng và thuật ngữ nội bộ; từ điển này ghi đè mọi thứ. Mỗi dòng: `từ<TAB>ngôn ngữ<TAB>loại<TAB>giá trị`.

```
skyphone	en	ipa	s k aɪ · f oʊ n
northwind	any	alias	north wind
zns	any	spell
```

Thư viện không kèm sẵn mục thương hiệu nào; cách đọc một thương hiệu là quyết định của chủ sở hữu thương hiệu đó.

## Hạn chế đã biết

- Tiếng Việt chỉ có một phương ngữ (Hà Nội). Bảng giọng miền Nam cần người bản ngữ rà soát nên chưa có.
- Nhận dạng ngôn ngữ dựa trên quy tắc, mới kiểm tra trên các câu chọn tay. Từ nhập nhằng đi theo từ lân cận; dùng `<en>`/`<vi>` khi cần chắc chắn.
- Từ đồng tả khác âm của tiếng Anh (`live`, `read`, `record`...) được chọn theo từ lân cận, không phải bộ gán nhãn từ loại.
- Tên riêng tiếng Anh ngoài từ điển được đọc từng chữ cái cho tới khi bạn huấn luyện mô hình (xem [README.md](README.md)).
- Chưa có thử nghiệm nghe; việc kiểm tra dựa trên test, bất biến trên văn bản thật và script kiểm tra độ bền.

Đầy đủ các tùy chọn và mô tả kỹ thuật (bằng tiếng Anh): [README.md](README.md), [docs/DESIGN.md](docs/DESIGN.md).

## Giấy phép

Apache License 2.0, xem [LICENSE](LICENSE). Từ điển tiếng Anh là CMU Pronouncing Dictionary (giấy phép kiểu BSD), xem [NOTICE](NOTICE).
