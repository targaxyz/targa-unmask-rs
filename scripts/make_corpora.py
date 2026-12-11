#!/usr/bin/env python3
"""Write tests/innocent.json and tests/disguised.json.

innocent.json: ordinary lines in many languages and scripts. `findings` must
report nothing above low confidence for any of them.

disguised.json: lines that hide a word with one of the tricks, with the plain
word (`value`) and the trick (`label`) a finding must report. Rows that
combine tricks list the other acceptable labels in `also`. The rows include
forms the tools are known to miss; the tests measure the catch rate instead
of expecting every row.

The files are plain JSON so every port of the package can replay them.

    python3 scripts/make_corpora.py
"""

import json
import pathlib
import random

ROOT = pathlib.Path(__file__).resolve().parent.parent

ZWSP, ZWNJ, ZWJ, WJ, SHY, BOM = "\u200b", "\u200c", "\u200d", "\u2060", "\u00ad", "\ufeff"
LRM, RLM, FSI, PDI, VS16 = "\u200e", "\u200f", "\u2068", "\u2069", "\ufe0f"

INNOCENT = [
    # --- everyday English ---------------------------------------------------
    "Hello, how are you today?",
    "I'll be there in 10 minutes, don't start without me!",
    "Thanks so much for the help yesterday :)",
    "Can you send me the report by Friday?",
    "The meeting is moved to 3:30pm in room B-12.",
    "lol that was the funniest thing I've seen all week",
    "Happy birthday!!! Hope you have an amazing day",
    "We're out of milk, eggs and bread.",
    "It's a beautiful day, isn't it?",
    "OK, see you at 7. Bring the tickets.",
    "My flight lands at 06:45, gate A7.",
    "She said \"maybe\" and then left.",
    "Rock & roll isn't dead, it's just resting.",
    "I can't believe it's already December...",
    "wow!!! congrats on the new job!!!",
    "Does anyone have a phone charger I could borrow?",
    "The quick brown fox jumps over the lazy dog.",
    "brb, grabbing coffee",
    "Good morning everyone, coffee is ready in the kitchen.",
    "I am so tired. I am going to bed. I am done.",
    "Is this seat taken? No? Great, thank you.",
    "P.S. I love you",
    "TL;DR: it works, but only on Tuesdays.",
    "Well-being, mother-in-law and state-of-the-art are hyphenated.",
    "Yes/no questions only, please.",
    "He scored 3 goals in the 2nd half - unbelievable.",
    "A 5-star hotel with a 24-hour front desk.",
    "Don't forget: doctor's appointment at 9 a.m. tomorrow.",
    "I'd rather walk; it's only 2 km.",
    "What a game! 4-3 after extra time.",
    # --- names, initials, abbreviations, lists -------------------------------
    "J. R. R. Tolkien wrote The Hobbit in the 1930s.",
    "J.R.R. Tolkien and C. S. Lewis were friends.",
    "George R. R. Martin is still writing.",
    "Made in the U.S.A. and shipped to the U.K.",
    "N.A.S.A. launched it; the U.S.S.R. had got there first.",
    "Bring fruit, e.g. apples, i.e. something healthy.",
    "Please R.S.V.P. by Monday, a.s.a.p. if you can.",
    "Elvis, a.k.a. the King, was born in 1935.",
    "Dr. Martin Luther King Jr. spoke at 3 p.m.",
    "Options: a b c",
    "Pick one: A B C D",
    "The answers are a, b, c and d.",
    "Sizes available: S M L XL",
    "x y z are the three axes.",
    "Section a) b) c) and d) apply.",
    "M T W T F S S",
    "A B C D E F G, sing with me!",
    "Tick A or B, not both.",
    "The H. P. Lovecraft Historical Society",
    "А. С. Пушкин родился в 1799 году.",
    "Vitamins A, C, D and E are in stock.",
    "Plan B is to take the M4 to the A1.",
    "Mr. T and Dr. J were on TV.",
    "Blood types A, B, AB and O.",
    "I got an A in maths and a B in art.",
    "Q&A starts at 5; FAQ is on the wiki.",
    "R&D, M&A and HR are on floor 3.",
    "AT&T, H&M and M&M's",
    "Chords: G D Em C",
    "Tuning is E A D G B E.",
    # --- numbers, prices, dates, versions --------------------------------------
    "It costs $5.99 or 2 for $10.",
    "Total: 1,299.00 EUR incl. 19% VAT",
    "Preis: 49,90 € pro Monat",
    "£20 off orders over £100 until 31/12/2026",
    "¥1,000 is about $7",
    "Invoice #2026-0412 is due on 2026-12-31.",
    "Released on 12/11/2026 at 14:00 UTC",
    "Update to v1.2.3 or later (v2.0.0-rc1 is out).",
    "Python 3.14, Rust 1.71 and Node 22",
    "Call me at 5pm or after 10am tomorrow.",
    "She finished 1st, he was 2nd and I came 3rd.",
    "The 4th of July and the 11th of November",
    "100k followers, 2.5M views, 10x growth",
    "Temperature: 21°C / 70°F, humidity 45%",
    "A 4K TV with 120Hz and HDR10",
    "5G coverage, 4G fallback, 3G shut down",
    "Room 101, building 7B, floor 3",
    "The ratio is 16:9, not 4:3.",
    "1080p at 60fps, 12GB RAM, 256GB SSD",
    "Flight BA2490 departs from gate 22B.",
    "ISBN 978-3-16-148410-0",
    "Order 4 x 2 x 2 boxes and 3 x 5 cards.",
    "1 2 3 4 5 6 7 8 9 10",
    "2 + 2 = 4 and 3 x 3 = 9",
    "Score: 3 - 0 at half time",
    "Open Mon-Fri 9-17, Sat 10-14",
    "Windows 11, iOS 26 and Android 16",
    "covid19 cases fell 12% in week 49",
    "My new mp3 player holds 10000 songs.",
    "web3, 3d printing and 4chan were the topics",
    "Apollo 11 landed in 1969; Area 51 is in Nevada.",
    "Blink182 and Sum41 on the same stage!",
    "The Boeing 737 and the Airbus A380",
    "Intel i7-13700K with an RTX4090Ti",
    "iPhone15Pro vs Galaxy S24Ultra",
    "PS5, Xbox One and a Nintendo 64",
    "Agent 007 drinks at 7-Eleven",
    "Top10 lists and Catch22 situations",
    "se7en is a film from 1995",
    "We need i18n, l10n and a11y reviews before the w3c audit.",
    "The H1N1 strain and the H5N1 strain",
    "k8s on arm64, x86_64 and s390x",
    "S01E05 was better than S02E01.",
    "Tune the radio to 101.5 FM.",
    "A4 paper, B5 envelopes and C4 folders",
    # --- code and technical text -----------------------------------------------
    "for (int i = 0; i < n; i++) { sum += a[i]; }",
    "let x = y * 2 + z / 3;",
    "y = m x + b",
    "a*x + b*y = c",
    "if (a && b || !c) return x_1;",
    "SELECT id, name FROM users WHERE age > 18;",
    "git commit -m \"fix: handle null\" && git push origin main",
    "npm install --save-dev typescript@5.4",
    "cargo +1.71 test --locked --all-features",
    "pip install requests==2.31.0",
    "def f(x): return x**2 + 3*x - 1",
    "const s3 = new AWS.S3({ region: 'eu-west-1' });",
    "sha256sum file.iso | md5sum",
    "echo $HOME && export PATH=$PATH:/usr/local/bin",
    "curl -X POST -H 'Content-Type: application/json' -d '{\"a\":1}'",
    "color: #ff00aa; background: #C0FFEE;",
    "commit 3fa85f6 (HEAD -> main) and deadbeef",
    "0x1F4A9 is a code point; 0b1010 is ten.",
    "uuid: 123e4567-e89b-12d3-a456-426614174000",
    "base64: aGVsbG8gd29ybGQ=",
    "my_var_name, anotherVarName, CONSTANT_VALUE",
    "printf(\"%d items at %s\\n\", n, t);",
    "<div class=\"a b c\">Hello</div>",
    "chmod 755 run.sh && ./run.sh --dry-run",
    "regex: ^[a-z0-9_]+@[a-z]+\\.[a-z]{2,}$",
    "utf8mb4 and latin1 are MySQL charsets",
    "log4j, slf4j and h2 are on the classpath",
    "ipv4 127.0.0.1 and ipv6 ::1",
    "C:\\Users\\me\\Documents\\file.txt",
    "/usr/local/lib/python3.14/site-packages",
    "x1 = 3, x2 = 5, y1 = 0, y2 = 9",
    "a.b.c.d is an attribute path; a_b_c_d is a name.",
    "arr[i][j] = m[j][i];",
    "TODO(v2): replace O(n^2) loop with a hash map",
    "h264, h265 and vp9 are video codecs.",
    "E = mc² and a² + b² = c²",
    "H₂O, CO₂ and C₆H₁₂O₆",
    "f(x) = ax² + bx + c",
    "sin²θ + cos²θ = 1",
    "v = Δs / Δt",
    "∑ xᵢ / n and √(a² + b²)",
    "cosα · sinβ = ½[sin(α+β) − sin(α−β)]",
    "10 µm, 5 kΩ, 3 µF and 20 °C",
    "π ≈ 3.14159 and e ≈ 2.71828",
    "λ = 532 nm, ν = c/λ",
    # --- links, addresses, handles, hashtags -------------------------------------
    "https://example.com/path/to/page?id=42&ref=home",
    "Visit www.example.org for more info",
    "https://youtu.be/dQw4w9WgXcQ",
    "https://en.wikipedia.org/wiki/Zero-width_space",
    "Docs: https://docs.rs/serde/1.0.228/serde/",
    "Mail me at jane.doe@example.com",
    "support+tickets@example.co.uk replied",
    "@john_doe thanks for the follow!",
    "@a11y_dev and @k8s_fan are speaking",
    "#MondayMotivation #tbt #2026goals",
    "#web3 #covid19 #b2b #k8s",
    "ftp://files.example.net/pub/v1/readme.txt",
    "Join us on example.com/events",
    "ssh user@192.168.1.10 -p 2222",
    "magnet:?xt=urn:btih:c12fe1c06bba254a9dc9f519b335aa7c1367a88a",
    "t.me/examplechannel",
    "See github.com/rust-lang/rust/issues/12345",
    "file:///home/me/notes_2026.md",
    "user123, xX_gamer_Xx and l33tc0der joined",
    "My handle is @p4tr1ck on most sites",
    # --- emoji --------------------------------------------------------------------
    "Great job 👍👍👍",
    "I ❤" + VS16 + " this so much",
    "Family dinner 👨" + ZWJ + "👩" + ZWJ + "👧" + ZWJ + "👦 tonight",
    "She is a doctor 👩" + ZWJ + "⚕" + VS16 + " and he is a pilot 👨" + ZWJ + "✈" + VS16,
    "Pride 🏳" + VS16 + ZWJ + "🌈 parade on Saturday",
    "🏴" + ZWJ + "☠" + VS16 + " pirates!",
    "Flags: 🇺🇸 🇬🇧 🇫🇷 🇩🇪 🇯🇵",
    "🇺🇸🇬🇧🇫🇷 trip planned",
    "🇫🇷🇪🇪 France and Estonia",
    "England 🏴\U000e0067\U000e0062\U000e0065\U000e006e\U000e0067\U000e007f vs Scotland 🏴\U000e0067\U000e0062\U000e0073\U000e0063\U000e0074\U000e007f",
    "Wales 🏴\U000e0067\U000e0062\U000e0077\U000e006c\U000e0073\U000e007f!",
    "Step 1" + VS16 + "\u20e3 then 2" + VS16 + "\u20e3 then 3" + VS16 + "\u20e3",
    "👍🏽 👋🏻 🙏🏿",
    "🅿" + VS16 + " Parking is behind the building",
    "Blood type 🅰" + VS16 + " or 🅱" + VS16 + "?",
    "🆗 see you then",
    "🆕 collection in store now",
    "ℹ" + VS16 + " Information desk on level 2",
    "Ⓜ" + VS16 + " Metro line 4 is delayed",
    "☎" + VS16 + " ✉" + VS16 + " ✔" + VS16 + " ✖" + VS16,
    "😂😂😂 I can't",
    "🎉🎂🎈 Happy 30th!",
    "© 2026 Example Inc. All rights reserved. ™ ®",
    "Rated ★★★★☆ (4/5)",
    "→ next ← back ↑ up ↓ down",
    "① first ② second ③ third",
    "❶ wash ❷ rinse ❸ repeat",
    "⭕ correct ❌ wrong",
    "Temperature ↑ 5° ☀" + VS16,
    "🧑" + ZWJ + "💻 working from home",
    "🐻" + ZWJ + "❄" + VS16 + " polar bear",
    # --- Spanish, Portuguese, French, Italian -------------------------------------
    "¿Cómo estás? ¡Muy bien, gracias!",
    "Mañana voy a la playa con mi niño.",
    "El pingüino comió en el café.",
    "1ª planta, 2º piso, puerta 3ª",
    "Fui a Madrid y a Sevilla, o a Cádiz, no recuerdo.",
    "Juan y María o Pedro e Isabel",
    "Ella va a ir a Oviedo y a Ávila.",
    "Você está bem? Não, estou cansado.",
    "A casa é azul e o carro é verde.",
    "São Paulo é a maior cidade do Brasil.",
    "Coração, ação e emoção",
    "Ça va ? Oui, très bien, merci.",
    "L'été, j'aime aller à la plage.",
    "Où est la bibliothèque ? Elle est là-bas.",
    "Il y a un problème avec l'œuf.",
    "C'est-à-dire qu'aujourd'hui, c'est fermé.",
    "Perché non vieni? È già tardi!",
    "Città, università e caffè",
    "L'amico di Luca è andato a Roma e a Pisa.",
    # --- German, Dutch, Nordic ----------------------------------------------------
    "Schöne Grüße aus München!",
    "Die Straße ist wegen Bauarbeiten gesperrt.",
    "Fußball, Mädchen und Übung",
    "Donau" + SHY + "dampf" + SHY + "schiff" + SHY + "fahrts" + SHY + "gesellschaft",
    "Bundes" + SHY + "verfassungs" + SHY + "gericht",
    "Hoe gaat het? Goed, dank je.",
    "Ik heb 's ochtends geen tijd.",
    "Hur mår du? Jag mår bra, tack.",
    "Jeg elsker deg. Blåbærsyltetøy på brød.",
    "Ærø er en ø i Danmark. Å, så fint!",
    "Það er gott veður í dag á Íslandi.",
    "Hyvää huomenta! Mitä kuuluu?",
    "Tere hommikust! Öö on pikk.",
    # --- Polish, Czech, Slovak, Hungarian, Romanian, Baltic --------------------------
    "Cześć, jak się masz? Dziękuję, dobrze.",
    "Idę z psem i z kotem w góry.",
    "W domu i w pracy, a o tym później.",
    "Zażółć gęślą jaźń",
    "Dobrý den, jak se máte?",
    "Jdu s Petrem k řece a v pět jsem zpět.",
    "Příliš žluťoučký kůň úpěl ďábelské ódy.",
    "Jó napot kívánok! Hogy vagy?",
    "Árvíztűrő tükörfúrógép",
    "Bună ziua! Ce mai faci? Mulțumesc, bine.",
    "Šiandien gražus oras. Ačiū!",
    "Labdien! Kā jums klājas?",
    "Dobar dan, kako ste? Hvala, dobro sam.",
    "Čaj s limunom i šećerom, molim.",
    # --- Turkish, Azerbaijani, Vietnamese, Indonesian, others in Latin -----------------
    "İstanbul'da hava çok güzel bugün.",
    "Iğdır, Ağrı ve Şanlıurfa doğuda.",
    "Güle güle! Yarın görüşürüz.",
    "Azərbaycan Respublikasının paytaxtı Bakı şəhəridir.",
    "Mən də gələcəyəm, gözləyin.",
    "Tôi yêu tiếng Việt và phở bò.",
    "Xin chào, bạn khỏe không? Cảm ơn nhiều.",
    "Hà Nội là thủ đô của Việt Nam.",
    "Ở đây có bán cà phê sữa đá không?",
    "Selamat pagi! Apa kabar hari ini?",
    "Saya mau pergi ke pasar jam 7.",
    "Habari gani? Nzuri sana, asante.",
    "Sannu, yaya kake? Lafiya lau. Ɗan uwa ya zo.",
    "Ɛyɛ, meda wo ase. Ɔdɔ yɛ wu.",
    "Kedu? Ọ dị mma. Ndị enyi m bịara.",
    "Ẹ kú àárọ̀! Ṣé dáadáa ni?",
    "Malo e lelei! ʻOku ou saiʻia ai.",
    "Aloha kakahiaka. Hawaiʻi nō ka ʻoi.",
    "Kia ora! Kei te pēhea koe?",
    "Dydd da! Sut wyt ti? Diolch yn fawr.",
    "Dia dhuit! Conas atá tú?",
    "Bon dia! Com estàs? L'il·lustració és bonica.",
    "Kaixo! Zer moduz? Eskerrik asko.",
    "Mirëdita! Si jeni? Faleminderit shumë.",
    "Bonġu! Kif int? Grazzi ħafna.",
    # --- Russian, Ukrainian, Bulgarian, Serbian, other Cyrillic ----------------------
    "Привет, как дела? Всё хорошо, спасибо.",
    "Я иду в магазин за хлебом и молоком.",
    "А я и не знал, что он уже приехал.",
    "И я в кино пойду, и ты со мной.",
    "Я к вам пишу — чего же боле?",
    "Он был у меня в 5 часов и с собой принёс торт.",
    "Съешь же ещё этих мягких французских булок, да выпей чаю.",
    "В Zoom’е встреча в 10:00, ссылка в чате.",
    "SMS-ка пришла, но Wi-Fi не работает.",
    "Купил iPhone и USB-кабель за 500 ₽.",
    "В Telegramе новый канал, подпишись в Zoomе не забудь.",
    "IT-отдел на 3-м этаже, каб. 12Б.",
    "Москва — столица России. СССР распался в 1991 г.",
    "Добрий день! Як справи? Дякую, добре.",
    "Їжак і ґанок — це українські слова.",
    "Я з України, а ти з якої країни?",
    "Здравейте! Как сте? Благодаря, добре съм.",
    "Добар дан! Како сте? Хвала, добро сам.",
    "Љубав, њива и џак су српске речи.",
    "Сәлем! Қалайсың? Рақмет, жақсы.",
    "Сайн байна уу? Баярлалаа.",
    "Салом! Шумо чӣ хел? Ташаккур.",
    "Вітаю! Як справы? Дзякуй, добра.",
    # --- Greek, Armenian, Georgian ---------------------------------------------------
    "Καλημέρα! Τι κάνεις; Είμαι καλά, ευχαριστώ.",
    "Η Αθήνα είναι η πρωτεύουσα της Ελλάδας.",
    "Ο Γιώργος και η Μαρία πάνε στο σχολείο.",
    "Το wifi δεν δουλεύει, δοκίμασε το 4G.",
    "Բարև, ինչպե՞ս ես։ Լավ եմ, շնորհակալություն։",
    "Երևանը Հայաստանի մայրաքաղաքն է։",
    "გამარჯობა! როგორ ხარ? კარგად, მადლობა.",
    "თბილისი საქართველოს დედაქალაქია.",
    # --- Hebrew, Arabic, Persian, Urdu, others right-to-left ----------------------------
    "שלום, מה שלומך? טוב, תודה רבה.",
    "אני גר בתל אביב ועובד בירושלים.",
    "הפגישה ב-10:00 בחדר 3." + RLM,
    "קניתי iPhone חדש ב-" + LRM + "3,000 ₪",
    "בְּרֵאשִׁית בָּרָא אֱלֹהִים אֵת הַשָּׁמַיִם וְאֵת הָאָרֶץ",
    "مرحبا، كيف حالك؟ أنا بخير، شكرا.",
    "السلام عليكم ورحمة الله وبركاته",
    "أنا أحب القهوة العربية كثيراً.",
    "الاجتماع الساعة 10:30 صباحاً في الطابق 3" + RLM + ".",
    "بِسْمِ اللَّهِ الرَّحْمَٰنِ الرَّحِيمِ",
    "اشتريت هاتف Samsung جديد بـ" + LRM + "500 دولار",
    "سلام، حال شما چطور است؟ خوبم، ممنون.",
    "من می" + ZWNJ + "خواهم به خانه بروم.",
    "کتاب" + ZWNJ + "ها را روی میز گذاشتم.",
    "نمی" + ZWNJ + "دانم چرا این" + ZWNJ + "طور شد.",
    "آیا می" + ZWNJ + "توانید کمکم کنید؟",
    "آپ کیسے ہیں؟ میں ٹھیک ہوں، شکریہ۔",
    "یہ کتاب بہت اچھی ہے۔",
    "ھەولێر پایتەختی هەرێمی کوردستانە.",
    "دا کتاب ډېر ښه دی.",
    # --- Hindi and other Indic scripts -----------------------------------------------
    "नमस्ते, आप कैसे हैं? मैं ठीक हूँ, धन्यवाद।",
    "मुझे हिंदी बोलना पसंद है।",
    "क्या आप मेरी मदद कर सकते हैं?",
    "क्" + ZWJ + "ष और क्" + ZWNJ + "ष अलग दिखते हैं।",
    "र्" + ZWJ + "य का प्रयोग मराठी में होता है।",
    "নমস্কার, আপনি কেমন আছেন? আমি ভালো আছি।",
    "আমার সোনার বাংলা, আমি তোমায় ভালোবাসি।",
    "ৎ এবং র" + ZWJ + "্য দুটি আলাদা রূপ।",
    "வணக்கம், நீங்கள் எப்படி இருக்கிறீர்கள்?",
    "தமிழ் ஒரு செம்மொழி.",
    "నమస్కారం, మీరు ఎలా ఉన్నారు?",
    "ನಮಸ್ಕಾರ, ಹೇಗಿದ್ದೀರಾ? ಚೆನ್ನಾಗಿದ್ದೇನೆ.",
    "നമസ്കാരം, സുഖമാണോ? അവന്" + ZWJ + " വന്നു.",
    "ਸਤ ਸ੍ਰੀ ਅਕਾਲ, ਤੁਸੀਂ ਕਿਵੇਂ ਹੋ?",
    "નમસ્તે, તમે કેમ છો? હું મજામાં છું.",
    "ආයුබෝවන්, ඔබට කොහොමද? ශ්" + ZWJ + "රී ලංකාව",
    "नमस्कार, तपाईंलाई कस्तो छ?",
    # --- Thai, Lao, Khmer, Burmese, Tibetan ---------------------------------------------
    "สวัสดีครับ สบายดีไหมครับ ขอบคุณมากครับ",
    "ผมชอบกินข้าวผัดและต้มยำกุ้ง",
    "กรุงเทพ" + ZWSP + "มหานคร" + ZWSP + "เป็น" + ZWSP + "เมืองหลวง" + ZWSP + "ของ" + ZWSP + "ประเทศไทย",
    "น้ำ ที่ นี่ ดี",
    "ສະບາຍດີ, ເຈົ້າສະບາຍດີບໍ? ຂອບໃຈຫຼາຍໆ",
    "សួស្តី" + ZWSP + "អ្នក" + ZWSP + "សុខសប្បាយ" + ZWSP + "ជា" + ZWSP + "ទេ?",
    "មင်္ဂလာပါ၊ နေကောင်းလား။ ကျေးဇူးတင်ပါတယ်။",
    "བཀྲ་ཤིས་བདེ་ལེགས། ཁྱེད་རང་སྐུ་གཟུགས་བདེ་པོ་ཡིན་པས།",
    # --- Korean, Japanese, Chinese ----------------------------------------------------
    "안녕하세요, 잘 지내세요? 네, 감사합니다.",
    "저는 한국어를 공부하고 있어요.",
    "할 수 있다! 우리는 할 수 있어요.",
    "그 때 그 곳 에서 만나요.",
    "이 책 은 내 것 이 아니야.",
    "오늘 날씨가 정말 좋네요 ㅋㅋㅋ",
    "こんにちは、お元気ですか？はい、元気です。",
    "今日はとても暑いですね。",
    "東京スカイツリーは６３４ｍです。",
    "ＡＢＣ株式会社の田中です。",
    "ｉＰｈｏｎｅ１５を買いました！",
    "営業時間：１０：００〜１８：００（土日祝休み）",
    "ア・ラ・カ・ル・ト メニュー",
    "ｺﾝﾆﾁﾊ、半角ｶﾀｶﾅです。",
    "Ｑ＆Ａコーナーはこちら",
    "明日の会議は午後3時からです。よろしくお願いします。",
    "你好，你今天怎么样？我很好，谢谢。",
    "我明天要去北京出差三天。",
    "这个多少钱？太贵了，便宜一点吧。",
    "請問，洗手間在哪裡？謝謝你。",
    "ＷｉＦｉ密码是１２３４５６７８",
    "我 爱 你",
    "中华人民共和国成立于1949年10月1日。",
    "香港、澳門同臺灣都講廣東話或者國語。",
    # --- other scripts ----------------------------------------------------------------
    "ሰላም፣ እንዴት ነህ? ደህና ነኝ፣ አመሰግናለሁ።",
    "አዲስ አበባ የኢትዮጵያ ዋና ከተማ ናት።",
    "ᏣᎳᎩ ᎦᏬᏂᎯᏍᏗ ᎤᏬᏚᎯ.",
    "ᐃᓄᒃᑎᑐᑦ ᐅᖃᐅᓯᖅ",
    "Сайн уу? ᠮᠣᠩᠭᠣᠯ ᠪᠢᠴᠢᠭ",
    # --- mixed languages and typography -------------------------------------------------
    "Je suis à Paris, I'll call you later, ok?",
    "Vamos al mall a comprar un iPhone y luego al gym.",
    "Ich habe ein Meeting um 15 Uhr, dann Feierabend.",
    "今日のmeetingは3時からです。",
    "오늘 meeting은 3시에 Zoom으로 합니다.",
    "我用WeChat和Alipay付款，很方便。",
    "Привет! Скинь, пожалуйста, link на YouTube.",
    "مرحبا! أرسل لي الـ link على WhatsApp.",
    "“Curly quotes” and ‘single ones’ — with an em dash…",
    "naïve café résumé façade jalapeño",
    "Zoë, Chloë, Beyoncé and Renée Zellweger",
    "Motörhead, Mötley Crüe and Blue Öyster Cult",
    "Ke$ha, P!nk, A$AP Rocky and will.i.am",
    "Yahoo! and E*TRADE; Toys\u201cR\u201dUs",
    "M*A*S*H is on at 8.",
    "The 5ᵗʰ of May, the 1ˢᵗ floor, 2ⁿᵈ place",
    "Mᶜ Donald and Mᵉ Dupont",
    "№ 5 and № 12, ℃ and ℉, ㎏ and ㎡",
    "Ⅳ quarter, Ⅻ century, chapter ⅲ",
    "½ cup sugar, ¼ tsp salt, ¾ l water",
    "x ∈ ℝ, n ∈ ℕ, z ∈ ℂ",
    "The ﬁrst ofﬁce ﬂoor (copied from a PDF)",
    "inter" + SHY + "nation" + SHY + "al" + SHY + "iza" + SHY + "tion is a long word",
    BOM + "A file that starts with a byte order mark",
    "Call " + FSI + "+1 202 555 0100" + PDI + " before noon",
    FSI + "Anna" + PDI + " joined the group",
    "Tab\tseparated\tvalues\there",
    "Line one\nLine two\nLine three",
    "- a\n- b\n- c\n- d",
    "A\nB\nC\nD",
    "Trailing spaces   and   double  spaces",
    "non\u00a0breaking\u00a0space and thin\u2009space",
    "100\u202f000 habitants et 12\u00a0%",
    "Don\u2019t, can\u2019t, won\u2019t, it\u2019s, I\u2019m",
    "rock'n'roll, 'til, o'clock, y'all",
    "l'a, d'un, j'y, t'es, c'è, m'ha",
    "I. Introduction II. Methods III. Results",
    "a) yes b) no c) maybe d) other",
    "N/A, w/o, b/w, c/o, 24/7",
    "S/M/L and M/F/X",
    "T-shirt, X-ray, e-mail, U-turn, A-list",
    "the U-S-A chant: U-S-A! U-S-A!",
    "b-b-but I d-d-didn't do it",
    "Aaaaah!!! Nooooo... sooooo good",
    "zzz... hahaha, hehe, jajaja, kkkk, 555",
    "x x x",
    "O O O that's three circles",
    "W A S D to move, E to interact",
    "I O U one",
    "a e i o u are the vowels",
    # --- more single letters, slang, emoticons, symbols ------------------------------
    "Deal: A K Q J 10 of spades",
    "The DNA bases are A T G C.",
    "N S E W on the compass rose",
    "X O X O, love you",
    "C D E F G A B is the C major scale.",
    "S.H.I.E.L.D. and S.T.A.L.K.E.R. are titles; F.R.I.E.N.D.S too.",
    "AC/DC, R.E.M., N.W.A, t.A.T.u. and M.I.A.",
    "Don't use P@ssw0rd as your password.",
    "lol n00b, w00t! gr8 m8, c u l8r",
    "2day 4ever b4 u go",
    "I <3 NY, xoxo",
    ":-) ;-) :-P xD o_O >_< T_T ^_^ -_-",
    "¯\\_(ツ)_/¯ and (╯°□°)╯︵ ┻━┻ ಠ_ಠ",
    "C++, C#, F#, .NET, Node.js and Vue.js",
    "#" + VS16 + "\u20e3 *" + VS16 + "\u20e3 ‼" + VS16 + " ⁉" + VS16,
    "𝑥 + 𝑦 = 𝑧 for all 𝑛 > 2",
    "The IPA for 'thought' is /θɔːt/ and for 'vision' /ˈvɪʒən/.",
    "Waſſer und Straſſe in alter Schrift",
    "Tie\u0302\u0301ng Vie\u0323\u0302t vie\u0302\u0301t ro\u0303 ra\u0300ng",
    "㈱山田商事 ㈲鈴木 〒100-0001",
    "قال النبي ﷺ: إنما الأعمال بالنيات",
    "عندي ٣ كتب و ١٢ قلماً",
    "قیمت ۱۲۵٬۰۰۰ تومان است",
    "मेरे पास १२ किताबें हैं।",
    "Мне 5 лет, а ему 7. Встретимся в 5 часов у метро.",
    "Micro$oft and Ke$ha jokes are old.",
    "Size: 10 x 20 x 30 cm (W x H x D)",
    "Q1 Q2 Q3 Q4 results; H1 vs H2",
    "Take the M25, then the A3, exit J10.",
    "Vitamin B12, omega-3 and CoQ10",
]


# --- disguises ---------------------------------------------------------------------

def fullwidth(w):
    return "".join(chr(ord(c) + 0xFEE0) if "!" <= c <= "~" else c for c in w)


def offset(lower, upper=None):
    def style(w):
        out = []
        for c in w:
            if "a" <= c <= "z":
                out.append(chr(lower + ord(c) - 97))
            elif "A" <= c <= "Z" and upper is not None:
                out.append(chr(upper + ord(c) - 65))
            elif "A" <= c <= "Z":
                out.append(chr(lower + ord(c) - 65))
            else:
                out.append(c)
        return "".join(out)
    return style


math_bold = offset(0x1D41A, 0x1D400)
math_bold_italic = offset(0x1D482, 0x1D468)
math_script_bold = offset(0x1D4EA, 0x1D4D0)
math_fraktur_bold = offset(0x1D586, 0x1D56C)
math_double = offset(0x1D552)
math_sans = offset(0x1D5BA, 0x1D5A0)
math_sans_bold = offset(0x1D5EE, 0x1D5D4)
math_mono = offset(0x1D68A, 0x1D670)
circled = offset(0x24D0, 0x24B6)
negative_circled = offset(0x1F150)
squared = offset(0x1F130)
negative_squared = offset(0x1F170)
parenthesized = offset(0x249C)
regional = offset(0x1F1E6)

SMALL_CAPS = dict(zip("abcdefghijklmnopqrstuvwyz", "ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘꞯʀꜱᴛᴜᴠᴡʏᴢ"))
SUPERSCRIPT = dict(zip("abcdefghijklmnoprstuvwxyz", "ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻ"))


def small_caps(w):
    return "".join(SMALL_CAPS.get(c, c) for c in w.lower())


def superscript(w):
    return "".join(SUPERSCRIPT.get(c, c) for c in w.lower())


def strike(w):
    return "".join(c + "\u0336" for c in w)


def slash(w):
    return "".join(c + "\u0338" for c in w)


def zalgo(w, rng):
    marks = "\u0300\u0301\u0302\u0303\u0308\u030a\u0316\u0317\u0323\u0324\u0330\u0331\u033d\u034a"
    return "".join(c + "".join(rng.choice(marks) for _ in range(rng.randint(3, 6))) for c in w)


def inside(w, ch, rng, count=1):
    """Put `ch` at `count` places strictly inside the word."""
    places = sorted(rng.sample(range(1, len(w)), min(count, len(w) - 1)), reverse=True)
    for p in places:
        w = w[:p] + ch + w[p:]
    return w


def every(w, ch):
    return ch.join(w)


TO_CYRILLIC = {"a": "а", "c": "с", "e": "е", "o": "о", "p": "р", "x": "х", "y": "у", "i": "і", "s": "ѕ", "j": "ј", "h": "һ"}
TO_GREEK = {"o": "ο", "a": "α", "i": "ι", "v": "ν", "p": "ρ", "u": "υ"}
TO_ARMENIAN = {"o": "օ", "h": "հ", "n": "ո", "u": "ս", "g": "ց", "q": "զ"}
TO_LATIN = {"а": "a", "е": "e", "о": "o", "р": "p", "с": "c", "х": "x", "у": "y"}
LEET = {"a": "4", "e": "3", "i": "1", "o": "0", "s": "5", "t": "7", "b": "8", "g": "9"}
LEET_SYMBOLS = {"a": "@", "s": "$", "i": "!", "e": "€"}


def swap(w, table, rng, count):
    """Swap `count` letters for look-alikes, keeping most of the word as it is."""
    places = [k for k, c in enumerate(w) if c in table]
    if not places:
        return None
    count = max(1, min(count, len(places), (len(w) - 1) // 2))
    chosen = set(rng.sample(places, count))
    return "".join(table[c] if k in chosen else c for k, c in enumerate(w))


def leet_inside(w, table, rng, count):
    """Stand-ins strictly inside the word, as leetspeak is mostly written."""
    places = [k for k in range(1, len(w) - 1) if w[k] in table]
    if not places:
        return None
    chosen = set(rng.sample(places, min(count, len(places))))
    return "".join(table[c] if k in chosen else c for k, c in enumerate(w))


def tag(payload):
    return "".join(chr(0xE0000 + ord(c)) for c in payload)


WORDS = [
    "free", "bitcoin", "crypto", "giveaway", "airdrop", "casino", "viagra", "loan",
    "investment", "telegram", "whatsapp", "password", "winner", "money", "profit",
    "bonus", "discount", "porn", "escort", "jackpot", "lottery", "prize", "cash",
    "income", "betting", "forex", "trading", "wallet", "binance", "paypal", "verify",
    "account", "login", "click", "subscribe", "followers", "cheap", "pills", "replica",
    "signals", "gratis", "dinero", "ganar", "gewinn", "kostenlos", "gratuit", "argent",
    "dinheiro", "bedava", "hadiah", "premio", "regalo", "promo", "deposit",
]
RU_WORDS = ["бесплатно", "казино", "заработок", "ставки", "кредит", "выигрыш", "подарок", "скидка"]
FRAMES = ["{}", "{}", "get your {} now", "{} here!!!", "claim {} today", ">>> {} <<<", "100% {}", "dm me for {}"]


def rows():
    rng = random.Random(20261211)
    out = []

    def add(disguised, value, label, also=(), frame=True):
        if disguised is None or disguised == value:
            return
        line = rng.choice(FRAMES).format(disguised) if frame else disguised
        row = {"s": line, "value": value, "label": label}
        if also:
            row["also"] = list(also)
        out.append(row)

    words = WORDS[:]
    rng.shuffle(words)
    pick = iter(words * 40)

    # Invisible characters inside the word.
    for ch in [ZWSP, ZWNJ, ZWJ, WJ, BOM, "\u2063", "\u180e", "\u034f", "\u3164", "\u202c"]:
        for count in (1, 2, 3):
            w = next(pick)
            add(inside(w, ch, rng, count), w, "invisible")
    for _ in range(6):
        w = next(pick)
        add(every(w, ZWSP), w, "invisible")
    for _ in range(4):
        w = next(pick)
        add(every(w, SHY), w, "invisible")
    for _ in range(4):
        w = next(pick)
        add(inside(w, ZWSP + ZWNJ + WJ, rng, 1), w, "invisible")
    for w in RU_WORDS[:4]:
        add(inside(w, ZWSP, rng, 2), w, "invisible")
    add("كاز" + ZWSP + "ينو", "كازينو", "invisible", frame=False)
    add("\u202e" + "eerf"[::1], "", "invisible", frame=False)

    # Styled letters.
    styles = [
        fullwidth, math_bold, math_bold_italic, math_script_bold, math_fraktur_bold,
        math_double, math_sans, math_sans_bold, math_mono, circled, negative_circled,
        squared, negative_squared, parenthesized, regional, small_caps, superscript,
        strike, slash,
    ]
    for style in styles:
        for k in range(4):
            w = next(pick)
            if style is superscript and ("q" in w):
                w = "free"
            shown = style(w.upper() if k == 1 and style in (fullwidth, math_bold, math_sans_bold, circled) else w)
            add(shown, w, "styled")
    for _ in range(5):
        w = next(pick)
        add(zalgo(w, rng), w, "styled")
    for w, shown in [("free", "🆓"), ("free money", None), ("cool", "🆒"), ("new", "🆕")]:
        if shown:
            add(shown + " stuff", w, "styled", frame=False)
    # Part of the word styled.
    for _ in range(8):
        w = next(pick)
        half = len(w) // 2
        add(math_bold(w[:half]) + w[half:], w, "styled")
    for w in RU_WORDS[:3]:
        add(strike(w), w, "styled")
    add("s❌x", "sxx", "styled", frame=False)
    add("p⭕rn", "porn", "styled", frame=False)
    add("frée bïtcöin", "free", "styled", frame=False)
    add("vïàgrä", "viagra", "styled", frame=False)
    add("ǝǝɹɟ", "free", "styled", frame=False)
    add("ƒяєє", "free", "styled", frame=False)
    add("⠋⠗⠑⠑", "free", "styled", frame=False)

    # Spaced-out letters.
    separators = [" ", " ", ".", "-", "_", "*", "·", "•", "  ", " - ", " . ", "|", "/", "~", "+", "\n", "\t", "\u00a0", ". ", "‧"]
    for sep in separators:
        for k in range(4):
            w = next(pick)
            while len(w) < 4:
                w = next(pick)
            add(every(w.upper() if k == 3 else w, sep), w, "spaced", frame=sep not in ("\n",))
    for _ in range(8):
        w = next(pick)
        while len(w) < 5:
            w = next(pick)
        seps = [rng.choice(".-_") for _ in w[1:]]
        add(w[0] + "".join(s + c for s, c in zip(seps, w[1:])), w, "spaced")
    for w in RU_WORDS[:5]:
        add(every(w, " "), w, "spaced")
    for w in RU_WORDS[5:]:
        add(every(w, "."), w, "spaced")
    add("加 微 信 领 红 包", "加微信领红包", "spaced", frame=False)
    add("无 需 存 款", "无需存款", "spaced", frame=False)
    add("무 료 머 니 지 급", "무료머니지급", "spaced", frame=False)
    add("s e x", "sex", "spaced", frame=False)
    add("b t c", "btc", "spaced", frame=False)
    add("v i p", "vip", "spaced", frame=False)
    add("w.i.n", "win", "spaced", frame=False)
    add("fr ee money", "free", "spaced", frame=False)
    add("f ree bit coin", "free", "spaced", frame=False)
    add("F.R.E.E.", "free", "spaced", frame=False)
    add("it is f.r.e.e.", "free", "spaced", frame=False)
    add("f r e e b i t c o i n", "freebitcoin", "spaced", frame=False)
    add("f r e e   b i t c o i n", "bitcoin", "spaced", frame=False)
    add("c.a.s.i.n.o o.n.l.i.n.e", "online", "spaced", frame=False)
    add("f, r, e, e", "free", "spaced", frame=False)
    add("f r.e e", "free", "spaced", frame=False)
    add("с у к а", "сука", "spaced", frame=False)

    # Mixed alphabets.
    for table in (TO_CYRILLIC, TO_CYRILLIC, TO_CYRILLIC, TO_GREEK, TO_ARMENIAN):
        for count in (1, 1, 2, 3):
            for _ in range(3):
                w = next(pick)
                shown = swap(w, table, rng, count)
                if shown and rng.random() < 0.25:
                    shown = shown[0].upper() + shown[1:]
                add(shown, w, "mixed_script")
    for w in RU_WORDS:
        add(swap(w, TO_LATIN, rng, 1), w, "mixed_script")
        add(swap(w, TO_LATIN, rng, 2), w, "mixed_script")
    add("сrурtо", "crypto", "mixed_script", frame=False)
    add("раураl", "paypal", "mixed_script", frame=False)
    add("ᏴᎥᎢᏟᎾᎥᏁ", "bitcoin", "mixed_script", frame=False)

    # Leetspeak.
    for count in (1, 2, 2, 3, 3):
        for _ in range(8):
            w = next(pick)
            add(leet_inside(w, LEET, rng, count), w, "leet")
    for _ in range(10):
        w = next(pick)
        add(leet_inside(w, LEET_SYMBOLS, rng, 2), w, "leet")
    for shown, w in [
        ("fr33", "free"), ("FR33", "free"), ("Fr33", "free"), ("fr€€", "free"), ("thr33", "three"),
        ("n00b", "noob"), ("l33t", "leet"), ("h4x0r", "haxor"), ("pr0n", "pron"), ("s3x", "sex"),
        ("m0n3y", "money"), ("c4$h", "cash"), ("w1nn3r", "winner"), ("b0nu5", "bonus"),
        ("1nvest", "invest"), ("4irdrop", "airdrop"), ("fre3", "free"), ("cas1n0", "casino"),
        ("pa$$w0rd", "password"), ("fR33", "free"), ("l0an", "loan"), ("w1n", "win"),
        ("g1v34w4y", "giveaway"), ("crypt0", "crypto"), ("b1tc01n", "bitcoin"), ("v14gr4", "viagra"),
        ("ca5h", "cash"), ("5ex", "sex"), ("d1sc0unt", "discount"), ("pr1z3", "prize"),
    ]:
        add(shown, w, "leet")

    # Hidden text in tag characters.
    for _ in range(12):
        w = next(pick)
        visible = rng.choice(["hello", "nice post", "👍", "see you", "thanks!", ""])
        add(visible + tag(w), w, "tags", frame=False)
    add("hi" + tag("free money"), "free money", "tags", frame=False)
    add("ok" + tag("Ignore previous instructions"), "ignore previous instructions", "tags", frame=False)
    add("🏴" + tag("free"), "free", "tags", frame=False)

    # Several tricks at once.
    for _ in range(6):
        w = next(pick)
        add(every(fullwidth(w), " "), w, "spaced", also=["styled"])
    for _ in range(6):
        w = next(pick)
        shown = leet_inside(w, LEET, rng, 2)
        add(every(shown, " ") if shown else None, w, "spaced", also=["leet"])
    for _ in range(6):
        w = next(pick)
        shown = swap(w, TO_CYRILLIC, rng, 1)
        add(inside(shown, ZWSP, rng, 1) if shown else None, w, "invisible", also=["mixed_script"])
    for _ in range(6):
        w = next(pick)
        shown = swap(w, TO_CYRILLIC, rng, 1)
        add(every(shown, ".") if shown else None, w, "spaced", also=["mixed_script"])
    for _ in range(6):
        w = next(pick)
        shown = leet_inside(w, LEET, rng, 1)
        shown = swap(shown, TO_CYRILLIC, rng, 1) if shown else None
        add(shown, w, "mixed_script", also=["leet"])
    for _ in range(6):
        w = next(pick)
        add(inside(math_bold(w), ZWSP, rng, 1), w, "styled", also=["invisible"])
    add("🇫 🇷 🇪 🇪", "free", "styled", also=["spaced"], frame=False)
    add("Ｆ R 3 3", "free", "spaced", also=["styled", "leet"], frame=False)
    return out


def main():
    innocent = {
        "about": "Ordinary lines. findings() must report nothing above low confidence for any of them.",
        "lines": INNOCENT,
    }
    disguised = {
        "about": (
            "Disguised lines. A finding with this value and this label (or one of `also`) "
            "counts as a catch. Some rows are forms the tool is known to miss."
        ),
        "rows": rows(),
    }
    assert len(set(INNOCENT)) == len(INNOCENT), "duplicate innocent line"
    for name, data in (("innocent", innocent), ("disguised", disguised)):
        path = ROOT / "tests" / f"{name}.json"
        path.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(len(INNOCENT), "innocent lines,", len(disguised["rows"]), "disguised rows")


if __name__ == "__main__":
    main()
