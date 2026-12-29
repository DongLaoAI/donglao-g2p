from donglaog2p import G2P

# Tự nhận diện tiếng Việt và tiếng Anh.
g2p = G2P(language=None)
text = "Tôi muốn go to the market lúc 3:30 pm."
print(g2p.phones(text))

# Chọn ngôn ngữ khi đã biết cách đọc mong muốn.
print(G2P(language="vi").normalize("hello 123"))
print(G2P(language="en").normalize("hello 123"))

# Lưu bản chuẩn hóa để tạo âm vị sau.
normalized_text = g2p.normalize(text)
print(normalized_text)
assert g2p.phones(normalized_text, normalized=True) == g2p.phones(text)

# Đặt cách đọc cho tên riêng và thương hiệu.
custom_g2p = G2P(lexicon={"zalo": "za lo", "skyphone": "skˈaɪfoʊn"})
print(custom_g2p.phones("Dùng Zalo nhé"))

# Cùng cách gọi cho một danh sách câu.
print(g2p.phones(["Xin chào", "Hello world"]))
