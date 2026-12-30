<p align="center">
  <img src="assets/logo.svg" alt="donglaog2p" width="520">
</p>

<p align="center">
  <a href="https://github.com/DongLaoAI/donglao-g2p/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/DongLaoAI/donglao-g2p/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://pypi.org/project/donglaog2p/"><img alt="PyPI" src="https://img.shields.io/pypi/v/donglaog2p"></a>
  <a href="LICENSE"><img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-blue"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Tiếng Việt</b></p>

**donglaog2p** giúp bạn chuẩn bị văn bản cho hệ thống chuyển văn bản thành giọng nói (TTS) tiếng Việt và tiếng Anh:

- Chuẩn hóa số, ngày tháng, giá tiền, đơn vị và từ viết tắt thành cách đọc.
- Chuyển văn bản thành âm vị (phoneme), tự chuẩn hóa nếu bạn chưa làm bước này.
- Đặt cách đọc cho tên riêng và thuật ngữ bằng `lexicon`.

## Cài đặt

Cần Python 3.10 trở lên. Thư viện không có phụ thuộc bắt buộc.

```bash
pip install donglaog2p
```

Hoặc dùng `uv add donglaog2p` nếu dự án của bạn dùng uv.
Có wheel cho Linux, Windows và macOS; cài từ mã nguồn thì cần Rust 1.97 trở lên.

## Đọc một câu

Tạo một đối tượng `G2P`, rồi gọi `phones` với câu bạn muốn đọc:

```python
from donglaog2p import G2P

g2p = G2P(language=None)

print(g2p.phones("Xin chào, bạn khỏe không?"))
# sin caːw2, ɓaːn5 xwɛ3 xoŋ.

print(g2p.phones("Hello world"))
# həlˈoʊ wɝːld

print(g2p.phones("Giá 100.000đ"))
# zaː1 mot5 cam ŋin2 ɗoŋ2
```

`phones` tự đọc số và từ viết tắt thành chữ trước khi tạo âm vị. Bạn có thể truyền văn bản gốc trực tiếp vào hàm này.
Dùng lại cùng đối tượng `g2p` cho các lần gọi tiếp theo để tận dụng từ điển và cache.

## Chọn ngôn ngữ

| Khởi tạo | Cách đọc |
|---|---|
| `G2P(language=None)` hoặc `G2P()` | tự nhận diện tiếng Việt và tiếng Anh, kể cả khi xuất hiện trong cùng câu |
| `G2P(language="vi")` | đọc theo tiếng Việt |
| `G2P(language="en")` | đọc theo tiếng Anh |

Chọn ngôn ngữ cụ thể khi bạn đã biết dữ liệu cần đọc bằng ngôn ngữ nào. Lựa chọn này áp dụng cho cả từ, số và từ viết tắt:

```python
vi_g2p = G2P(language="vi")
en_g2p = G2P(language="en")

print(vi_g2p.normalize("hello 123"))
# hello một trăm hai mươi ba

print(en_g2p.normalize("hello 123"))
# hello one hundred twenty three
```

Với câu trộn hai ngôn ngữ, dùng `language=None`:

```python
print(g2p.phones("Tôi muốn go to the market lúc 3:30 pm."))
# toj muən1 ɡoʊ tə ðə mˈɑːrkət luk1 ɓaː zɤ2 ɓaː mɯəj fut1 ciəw2.
```

Nếu câu chỉ có số hoặc không đủ thông tin để nhận diện, chế độ tự động ưu tiên tiếng Việt.

## Chuẩn hóa văn bản trước khi tạo âm vị

Dùng `normalize` khi bạn muốn xem hoặc lưu nội dung đã được chuyển thành cách đọc:

```python
print(g2p.normalize("Giá 100.000đ"))
# Giá một trăm nghìn đồng
```

Sau đó có thể dùng bản đã lưu để tạo âm vị:

```python
text = "Tôi muốn go to the market lúc 3:30 pm."
normalized_text = g2p.normalize(text)
phones = g2p.phones(normalized_text, normalized=True)

assert phones == g2p.phones(text)
```

Truyền `normalized=True` khi đầu vào là kết quả của `normalize` với cùng cấu hình.
Bản chuẩn hóa có thể kèm thẻ như `<en>...</en>` hoặc `<spell>...</spell>` để giữ cách đọc đã chọn; hãy giữ nguyên chúng khi lưu lại.

Trong câu tiếng Việt, các cụm liệt kê trong `rust/data/en/phrases.tsv` (`world cup`, `man city`, `living room`, ...) được đọc
bằng tiếng Anh, và chữ cái đơn trong `<en>...</en>` được đọc theo tên chữ cái tiếng Anh (`<en>c p u</en>`).

## Âm thanh phi ngôn ngữ

Viết âm thanh dưới dạng `[tên]` (hoặc tên tiếng Anh `[laugh]`, `[cough]`, ...); mỗi âm thành một ký hiệu, theo thứ tự:

| `[cười]` `[hắt hơi]` `[hắng giọng]` `[ngân nga]` `[ợ]` `[ho]` `[rên]` `[thở dài]` |
|---|
| ⓪ ① ② ③ ④ ⑤ ⑥ ⑦ |

```python
G2P().phones("Chào [cười] bạn.")   # caːw2 ⓪ ɓaːn5.
```

## Tùy chỉnh cách đọc với lexicon

Với tên riêng, thương hiệu hoặc thuật ngữ cần cách đọc cụ thể, truyền một dict `{từ: âm_vị}` khi khởi tạo:

```python
custom_g2p = G2P(language=None, lexicon={
    "zalo": "za lo",
    "skyphone": "skˈaɪfoʊn",
    "kaiser": "kˈaɪzɚ",
})

print(custom_g2p.phones("Dùng Zalo nhé"))
# zuŋ2 za lo ɲɛ1
```

Khóa là một từ hoặc mã xuất hiện trong văn bản, không phân biệt hoa thường: `zalo`, `Zalo` và `ZALO` dùng chung một mục.
Giá trị là cách đọc theo ký hiệu âm vị của thư viện; tên tiếng Việt nhiều âm tiết dùng dấu cách, như `"za lo"`.
Các mục này được ưu tiên hơn cách đọc có sẵn, kể cả với từ viết tắt. Giá trị không hợp lệ sẽ báo `ValueError` ngay khi khởi tạo.

## Đầu ra gọn cho mô hình đọc từng ký tự

`G2P(compact=True)` viết mỗi âm vị bằng đúng một ký tự (`aː` → `A`, `tʰ` → `T`, trọng âm → chữ Cyrillic).
`donglaog2p.notation.expand` đổi ngược về IPA, `COMPACT_VOCAB` là danh sách ký tự. Lexicon vẫn viết bằng IPA.

```python
print(G2P(compact=True).phones("Xin chào, bạn khỏe không?"))
# sin cAw2, ɓAn5 xwɛ3 xoŋ.
```

## Xử lý nhiều câu

Cả `normalize` và `phones` đều nhận một câu hoặc danh sách câu. Kết quả giữ nguyên thứ tự đầu vào:

```python
texts = ["Xin chào", "Hello world", "Giá 100.000đ"]

normalized_texts = g2p.normalize(texts)
phonemes = g2p.phones(texts)

for text, phones in zip(texts, phonemes):
    print(text)
    print(phones)
    print()
```

Với file lớn, đọc từng dòng hoặc chia thành các danh sách nhỏ để tiết kiệm RAM.
Xem [ví dụ đọc file](examples/run_file.py) và [ví dụ sử dụng](examples/quickstart.py).

## Đọc hiểu kết quả

Các từ được ngăn cách bằng dấu cách. Âm tiết tiếng Việt có chữ số thanh điệu ở cuối (trừ thanh ngang); từ tiếng Anh có dấu nhấn khi cần.

| Ví dụ | Ý nghĩa |
|---|---|
| `caːw2` | một âm tiết tiếng Việt, thanh `2` là huyền |
| `1`, `2`, `3`, `4`, `5` | sắc, huyền, hỏi, ngã, nặng; thanh ngang không ghi |
| `həlˈoʊ` | một từ tiếng Anh; `ˈ` đi liền trước nguyên âm mang trọng âm chính |
| `,` và `.` | dấu câu, viết sát từ đứng trước; `?`, `!`, `;`, `:` và dấu chấm lửng được viết thành `.` |

Tiếng Việt theo cách đọc Hà Nội, tiếng Anh theo giọng Mỹ phổ thông.
Nên nhập tiếng Việt có dấu; từ tiếng Anh ngoài từ điển do mô hình tích hợp đọc nên có thể sai. Dùng `lexicon` để đặt cách đọc cho các từ cần chỉnh.
Xem thêm [các giới hạn hiện tại](docs/LIMITATIONS.md).

## Mã nguồn

Phần lõi viết bằng Rust (`rust/src/core/`, dữ liệu trong `rust/data/`); `src/donglaog2p/` chỉ là lớp Python mỏng gọi vào lõi.
Xem [cấu trúc và cách thêm ngôn ngữ](docs/DESIGN.md), [hướng dẫn đóng góp](CONTRIBUTING.md) và [lịch sử thay đổi](CHANGELOG.md).

## Giấy phép

Apache License 2.0, xem [LICENSE](LICENSE). Từ điển CMU Pronouncing Dictionary có giấy phép kiểu BSD, xem [NOTICE](NOTICE).

## Liên hệ và trích dẫn

Báo lỗi qua [GitHub Issues](https://github.com/DongLaoAI/donglao-g2p/issues); lỗ hổng bảo mật xem [SECURITY.md](SECURITY.md). Trích dẫn: [CITATION.cff](CITATION.cff).
