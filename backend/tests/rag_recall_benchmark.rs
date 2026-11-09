use hastag_api::application::query_planner::QueryPlanner;
use hastag_api::domain::rag_chunks::{
    decompose_user_profile, Gender, HabitStatus, HardFilterMetadata, Intent, ProfileChunk,
    UserProfileInput,
};
use hastag_api::infrastructure::hybrid_rag::HybridRagEngine;
use std::collections::HashMap;

/// Helper to generate deterministic dense pseudo-embeddings for semantic topics.
/// Vector dimension: 32 (unit normalized).
fn generate_semantic_embedding(text: &str, tags: &[String]) -> Vec<f32> {
    let mut vec = vec![0.0f32; 32];
    let lower = text.to_lowercase();

    let topics: &[(&[&str], usize)] = &[
        (&["cafe", "coffee", "คาเฟ่", "กาแฟ", "latte", "slow life"], 0),
        (
            &["gym", "fitness", "workout", "ออกกำลังกาย", "เวท", "muscle"],
            1,
        ),
        (&["running", "marathon", "วิ่ง", "jogging"], 2),
        (
            &["climbing", "hiking", "ปีนผา", "เดินป่า", "outdoor", "trekking"],
            3,
        ),
        (
            &["art", "painting", "watercolor", "วาดรูป", "gallery", "ศิลปะ"],
            4,
        ),
        (&["cat", "ทาสแมว", "kitten", "เหมียว", "รักแมว"], 5),
        (&["dog", "ทาสหมา", "puppy", "สุนัข", "รักหมา"], 6),
        (&["boardgame", "board game", "บอร์ดเกม", "tabletop"], 7),
        (
            &["gaming", "game", "esports", "เล่นเกม", "ps5", "pc gamer"],
            8,
        ),
        (&["anime", "manga", "อนิเมะ", "cosplay", "otaku"], 9),
        (&["book", "reading", "อ่านหนังสือ", "หนอนหนังสือ", "novel"], 10),
        (
            &["music", "concert", "ดนตรี", "livehouse", "guitar", "indie"],
            11,
        ),
        (&["travel", "backpack", "เที่ยว", "japan", "roadtrip"], 12),
        (
            &["cooking", "baking", "ทำอาหาร", "ขนม", "foodie", "chef"],
            13,
        ),
        (&["wine", "cocktail", "craft beer", "ไวน์", "บาร์"], 14),
        (
            &["scuba", "diving", "ดำน้ำ", "ทะเล", "beach", "freedive"],
            15,
        ),
        (
            &["yoga", "pilates", "โยคะ", "meditation", "mindfulness"],
            16,
        ),
        (&["tech", "software", "code", "startup", "ai", "crypto"], 17),
        (
            &["introvert", "เก็บตัว", "รักความสงบ", "homebody", "quiet"],
            18,
        ),
        (&["extrovert", "party", "สายตี้", "เข้าสังคม", "energetic"], 19),
        (
            &["serious", "แต่งงาน", "หาแฟน", "long term", "relationship"],
            20,
        ),
        (&["casual", "friends", "เพื่อน", "hangout"], 21),
    ];

    for (keywords, dim) in topics {
        for kw in *keywords {
            if lower.contains(kw) {
                vec[*dim] += 1.5;
            }
            for tag in tags {
                if tag.to_lowercase().contains(kw) {
                    vec[*dim] += 2.0;
                }
            }
        }
    }

    // Normalize to unit vector
    let norm: f32 = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
    vec
}

struct BenchmarkQuery {
    name: &'static str,
    query_text: &'static str,
    seeker_persona: &'static str,
    ground_truth_ids: Vec<&'static str>,
}

fn create_52_benchmark_profiles() -> Vec<UserProfileInput> {
    vec![
        // 1-10: Bangkok Women
        UserProfileInput {
            user_id: "u01_ploy".into(),
            display_name: "Ploy".into(),
            age: 24,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ชอบไปคาเฟ่ ถ่ายรูปกล้องฟิล์ม เล่นโยคะ #cafehopping #yoga".into(),
            personality_values: "Introverted ใจเย็น รักความสงบ ชอบอ่านหนังสือในห้อง".into(),
            ideal_partner_criteria: "ผู้ชายอายุ 24-30 ไม่สูบบุหรี่ รักสัตว์ คุยรู้เรื่อง".into(),
            tags: vec![
                "#cafehopping".into(),
                "#yoga".into(),
                "#ทาสแมว".into(),
                "#introvert".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(24),
                max_age: Some(30),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u02_faye".into(),
            display_name: "Faye".into(),
            age: 26,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เข้ายิม เล่นเวท วิ่งมาราธอน กินคลีน #gym #fitness #running".into(),
            personality_values: "Extroverted แอคทีฟ มีวินัยสูง ชอบตั้งเป้าหมายในชีวิต".into(),
            ideal_partner_criteria: "ผู้ชายอายุ 25-32 ออกกำลังกายสม่ำเสมอ ไม่สูบบุหรี่ ไม่ดื่มหนัก".into(),
            tags: vec![
                "#workout".into(),
                "#gym".into(),
                "#marathon".into(),
                "#fit".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(25),
                max_age: Some(32),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u03_lin".into(),
            display_name: "Lin".into(),
            age: 23,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เล่นบอร์ดเกม เล่นเกมคอนโซล ดูอนิเมะ #boardgame #anime".into(),
            personality_values: "เด็กเนิร์ด น่ารัก อารมณ์ดี ชอบอยู่บ้านวันหยุด".into(),
            ideal_partner_criteria: "ผู้ชายอายุ 22-29 เล่นบอร์ดเกมด้วยกันได้ ไม่สูบ".into(),
            tags: vec!["#boardgame".into(), "#anime".into(), "#gaming".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(22),
                max_age: Some(29),
                location: Some("Bangkok".into()),
                intent: Some(Intent::Dating),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::DoesNotMatter),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u04_bow".into(),
            display_name: "Bow".into(),
            age: 25,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เลี้ยงน้องหมาโกลเด้น ทำเบเกอรี่ อบขนมปัง #doglover #baking".into(),
            personality_values: "อบอุ่น ใจดี รักครอบครัว ชอบทำอาหารให้คนอื่นกิน".into(),
            ideal_partner_criteria: "ผู้ชายอายุ 25-32 รักสุนัข ทาสหมา ทัศนคติดี ไม่สูบบุหรี่".into(),
            tags: vec![
                "#doglover".into(),
                "#ทาสหมา".into(),
                "#baking".into(),
                "#foodie".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(25),
                max_age: Some(32),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u05_grace".into(),
            display_name: "Grace".into(),
            age: 28,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ไปงานคอนเสิร์ต ฟังเพลงอินดี้ จิบไวน์ คุยงานศิลปะ #music #wine".into(),
            personality_values: "Deep talker หลงใหลในดนตรีและความคิดสร้างสรรค์".into(),
            ideal_partner_criteria: "ผู้ชาย 27-35 มีรสนิยมเพลง ชอบงานอาร์ต คุยแลกเปลี่ยนความคิด".into(),
            tags: vec![
                "#music".into(),
                "#indie".into(),
                "#wine".into(),
                "#art".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(27),
                max_age: Some(35),
                location: Some("Bangkok".into()),
                intent: Some(Intent::Dating),
                smoking: Some(HabitStatus::DoesNotMatter),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u06_mew".into(),
            display_name: "Mew".into(),
            age: 22,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "คาเฟ่ฮอปปิ้ง ถ่ายติ๊กต็อก ทาสแมว มีแมว 2 ตัว #cafe #catlover".into(),
            personality_values: "สดใส ร่าเริง ชอบเที่ยวคาเฟ่ใหม่ๆ ทุกเสาร์อาทิตย์".into(),
            ideal_partner_criteria: "ผู้ชายอายุ 22-28 เข้ากับแมวได้ ชอบถ่ายรูปให้แฟน".into(),
            tags: vec![
                "#cafe".into(),
                "#cafehopping".into(),
                "#ทาสแมว".into(),
                "#catlover".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(22),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Never),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u07_june".into(),
            display_name: "June".into(),
            age: 27,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ปีนผาจำลอง เดินป่า แคมป์ปิ้ง รักการผจญภัย #climbing #hiking".into(),
            personality_values: "ลุยๆ รักธรรมชาติ ชอบท้าทายตัวเอง กล้าได้กล้าเสีย".into(),
            ideal_partner_criteria: "ผู้ชาย 26-34 ลุยธรรมชาติ ปีนผาด้วยกัน ไม่สูบบุหรี่".into(),
            tags: vec![
                "#climbing".into(),
                "#hiking".into(),
                "#adventure".into(),
                "#ปีนผา".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(26),
                max_age: Some(34),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u08_kwan".into(),
            display_name: "Kwan".into(),
            age: 30,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ดำน้ำลึก Scuba diving เที่ยวเกาะ ทะเล ถ่ายรูปใต้น้ำ #scuba".into(),
            personality_values: "รักอิสระ ใจกว้าง ชอบโลกใต้ทะเล ใช้ชีวิตอย่างคุ้มค่า".into(),
            ideal_partner_criteria: "หนุ่ม 28-38 ดำน้ำด้วยกัน รักทะเล ไม่สูบบุหรี่".into(),
            tags: vec![
                "#scuba".into(),
                "#diving".into(),
                "#beach".into(),
                "#travel".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(28),
                max_age: Some(38),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u09_bell".into(),
            display_name: "Bell".into(),
            age: 25,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ชอบดื่มคราฟต์เบียร์ สังสรรค์ ปาร์ตี้วันศุกร์ สูบบุหรี่ไฟฟ้า #craftbeer #vape".into(),
            personality_values: "สายปาร์ตี้ คุยเก่ง เฟรนด์ลี่ ชอบสนุกกับชีวิต".into(),
            ideal_partner_criteria: "ชายหรือหญิง ดื่มเบียร์ด้วยกันได้ ไม่ซีเรียสเรื่องสูบ".into(),
            tags: vec!["#craftbeer".into(), "#party".into(), "#nightlife".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Any),
                min_age: Some(22),
                max_age: Some(35),
                location: Some("Bangkok".into()),
                intent: Some(Intent::Casual),
                smoking: Some(HabitStatus::Regularly),
                drinking: Some(HabitStatus::Regularly),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u10_nicha".into(),
            display_name: "Nicha".into(),
            age: 26,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "อ่านหนังสือ พัฒนาตัวเอง ฟังพอดแคสต์ เทคสตาร์ทอัพ #reading #tech".into(),
            personality_values: "มุ่งมั่น ทะเยอทะยาน ให้ความสำคัญกับ growth mindset".into(),
            ideal_partner_criteria: "ผู้ชาย 25-33 ทำงานสายเทค มีเป้าหมายชัดเจน ไม่สูบ".into(),
            tags: vec![
                "#reading".into(),
                "#tech".into(),
                "#startup".into(),
                "#mindset".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(25),
                max_age: Some(33),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        // 11-20: Bangkok Men
        UserProfileInput {
            user_id: "u11_ken".into(),
            display_name: "Ken".into(),
            age: 27,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เพาะกาย เวทเทรนนิ่ง ฟิตเนส วิ่งสวนลุม #gym #workout #fitness".into(),
            personality_values: "มีระเบียบวินัย ชอบพัฒนาสุขภาพตนเอง มองโลกแง่ดี".into(),
            ideal_partner_criteria: "ผู้หญิง 22-28 ดูแลตัวเอง ออกกำลังกาย ไม่สูบบุหรี่".into(),
            tags: vec![
                "#gym".into(),
                "#fitness".into(),
                "#workout".into(),
                "#healthy".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(22),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u12_boss".into(),
            display_name: "Boss".into(),
            age: 26,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เล่นบอร์ดเกม Catan, Terraforming Mars และเล่นเกม RPG #boardgame"
                .into(),
            personality_values: "ใจเย็น ชอบคิดวิเคราะห์ เฮฮากับเพื่อนๆ สนุกกับการแก้โจทย์".into(),
            ideal_partner_criteria: "ผู้หญิง 22-28 ชอบเล่นเกม บอร์ดเกม หรืออนิเมะ ไม่สูบบุหรี่".into(),
            tags: vec![
                "#boardgame".into(),
                "#gaming".into(),
                "#anime".into(),
                "#บอร์ดเกม".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(22),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::Dating),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u13_art".into(),
            display_name: "Art".into(),
            age: 28,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ดริปกาแฟ ไปคาเฟ่ถ่ายรูป เลี้ยงแมว 3 ตัว #coffee #cafe #ทาสแมว".into(),
            personality_values: "Introvert รักความสงบ อ่อนโยน ชอบสโลว์ไลฟ์".into(),
            ideal_partner_criteria: "ผู้หญิง 22-28 รักแมว ชอบไปนั่งคาเฟ่เงียบๆ ด้วยกัน ไม่สูบบุหรี่".into(),
            tags: vec![
                "#cafe".into(),
                "#coffee".into(),
                "#ทาสแมว".into(),
                "#introvert".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(22),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Never),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u14_top".into(),
            display_name: "Top".into(),
            age: 29,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ปีนผาจำลอง Bouldering วิ่งเทรล แคมป์ปิ้ง #climbing #hiking".into(),
            personality_values: "ชอบลุย ท้าทาย รักธรรมชาติ ติดดิน สบายๆ".into(),
            ideal_partner_criteria: "ผู้หญิง 24-30 สายลุย ปีนผา เดินป่าด้วยกันได้ ไม่สูบบุหรี่".into(),
            tags: vec![
                "#climbing".into(),
                "#hiking".into(),
                "#ปีนผา".into(),
                "#trail".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(24),
                max_age: Some(30),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u15_mark".into(),
            display_name: "Mark".into(),
            age: 31,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies:
                "Software engineer, reading, running, cooking Italian food #tech #cooking".into(),
            personality_values:
                "Thoughtful, ambitious, growth-oriented, values clear communication".into(),
            ideal_partner_criteria: "Female 25-32 in Bangkok, non-smoker, career-driven and warm"
                .into(),
            tags: vec![
                "#tech".into(),
                "#running".into(),
                "#cooking".into(),
                "#reading".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(25),
                max_age: Some(32),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u16_nat".into(),
            display_name: "Nat".into(),
            age: 25,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "พาสุนัขไซบีเรียนเดินเล่น วิ่งสวนสาธารณะ ทำบาร์บีคิว #doglover #ทาสหมา".into(),
            personality_values: "อารมณ์ดี ขี้เล่น อบอุ่น มีความสุขกับสิ่งง่ายๆ".into(),
            ideal_partner_criteria: "ผู้หญิง 22-28 รักสุนัข ใจดี ไม่สูบบุหรี่".into(),
            tags: vec![
                "#doglover".into(),
                "#ทาสหมา".into(),
                "#dogs".into(),
                "#outdoor".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(22),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u17_bank".into(),
            display_name: "Bank".into(),
            age: 26,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เล่นเกมยิงปืน สตรีมเกม ดูแข่งอีสปอร์ต สูบบุหรี่ #gaming #esports".into(),
            personality_values: "นอนดึก สายชิล ชอบความตื่นเต้นในเกม".into(),
            ideal_partner_criteria: "สาวเล่นเกม คุยกันถูกคอ สูบบุหรี่ได้".into(),
            tags: vec!["#gaming".into(), "#esports".into(), "#streamer".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(20),
                max_age: Some(30),
                location: Some("Bangkok".into()),
                intent: Some(Intent::Casual),
                smoking: Some(HabitStatus::Regularly),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u18_ohm".into(),
            display_name: "Ohm".into(),
            age: 30,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "Scuba diving ครูสอนดำน้ำ เที่ยวทะเล ถ่ายคลิป Gopro #scuba".into(),
            personality_values: "รักทะเล รักธรรมชาติ ใจเย็น เป็นผู้นำและดูแลคนเก่ง".into(),
            ideal_partner_criteria: "ผู้หญิง 24-34 ชอบทะเล หรืออยากหัดดำน้ำ ไม่สูบบุหรี่".into(),
            tags: vec![
                "#scuba".into(),
                "#diving".into(),
                "#ocean".into(),
                "#travel".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(24),
                max_age: Some(34),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u19_james".into(),
            display_name: "James".into(),
            age: 32,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เล่นดนตรีสด กีตาร์โฟล์ค ฟังแผ่นเสียง จิบเบียร์คราฟต์ #music #guitar".into(),
            personality_values: "ศิลปิน อ่อนโยน เข้าใจความรู้สึกคนอื่น ชอบความเรียบง่าย".into(),
            ideal_partner_criteria: "ผู้หญิง 24-32 ชอบฟังเพลง คุยเรื่องชีวิตได้ลึกซึ้ง".into(),
            tags: vec![
                "#music".into(),
                "#guitar".into(),
                "#indie".into(),
                "#craftbeer".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(24),
                max_age: Some(32),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Socially),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u20_golf".into(),
            display_name: "Golf".into(),
            age: 28,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ถ่ายภาพสตรีท ไปแกลเลอรี คาเฟ่ดีไซน์สไตล์มินิมอล #photography #art".into(),
            personality_values: "ช่างสังเกต ละเอียดอ่อน ให้เกียรติคนอื่นเสมอ".into(),
            ideal_partner_criteria: "ผู้หญิง 22-29 ชอบศิลปะ คาเฟ่ ถ่ายรูป ไม่สูบบุหรี่".into(),
            tags: vec![
                "#photography".into(),
                "#art".into(),
                "#cafehopping".into(),
                "#minimal".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(22),
                max_age: Some(29),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        // 21-30: Chiang Mai Community
        UserProfileInput {
            user_id: "u21_mint".into(),
            display_name: "Mint".into(),
            age: 24,
            gender: Gender::Female,
            location: "Chiang Mai".into(),
            lifestyle_hobbies: "วาดรูปสีน้ำ จัดดอกไม้ เดินป่าดอยสุเทพ สโลว์ไลฟ์ #art #slowlife".into(),
            personality_values: "รักความสงบ อ่อนโยน ใกล้ชิดธรรมชาติ ไม่ชอบความวุ่นวาย".into(),
            ideal_partner_criteria: "ผู้ชาย 24-32 อยู่เชียงใหม่ รักธรรมชาติ ไม่สูบบุหรี่ ไม่ดื่มหนัก".into(),
            tags: vec![
                "#art".into(),
                "#slowlife".into(),
                "#hiking".into(),
                "#nature".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(24),
                max_age: Some(32),
                location: Some("Chiang Mai".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Never),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u22_tar".into(),
            display_name: "Tar".into(),
            age: 28,
            gender: Gender::Male,
            location: "Chiang Mai".into(),
            lifestyle_hobbies: "คั่วกาแฟ specialty coffee ขี่มอเตอร์ไซค์เที่ยวแม่ฮ่องสอน #coffee #travel"
                .into(),
            personality_values: "เป็นกันเอง สบายๆ รักการเดินทางและกลิ่นกาแฟ".into(),
            ideal_partner_criteria: "ผู้หญิง 22-30 ชอบกาแฟ เที่ยวภูเขาด้วยกันได้ ไม่สูบบุหรี่".into(),
            tags: vec![
                "#coffee".into(),
                "#travel".into(),
                "#chiangmai".into(),
                "#roadtrip".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(22),
                max_age: Some(30),
                location: Some("Chiang Mai".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u23_fern".into(),
            display_name: "Fern".into(),
            age: 25,
            gender: Gender::Female,
            location: "Chiang Mai".into(),
            lifestyle_hobbies: "เล่นโยคะกลางแจ้ง ปลูกต้นไม้ ทำอาหารมังสวิรัติ #yoga #vegan".into(),
            personality_values: "มีสติ รักษ์โลก จิตใจดี รักสัตว์ ทาสแมว".into(),
            ideal_partner_criteria: "ชายหรือหญิง 24-32 สุขภาพดี ไม่สูบบุหรี่ รักสัตว์".into(),
            tags: vec![
                "#yoga".into(),
                "#vegan".into(),
                "#nature".into(),
                "#ทาสแมว".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Any),
                min_age: Some(24),
                max_age: Some(32),
                location: Some("Chiang Mai".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Never),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u24_kla".into(),
            display_name: "Kla".into(),
            age: 30,
            gender: Gender::Male,
            location: "Chiang Mai".into(),
            lifestyle_hobbies: "วิ่งเทรล วิ่งมาราธอน ขึ้นดอยอินทนนท์ ปั่นจักรยาน #running #trail".into(),
            personality_values: "พลังบวก ไม่ยอมแพ้ ชอบฝึกความอดทน".into(),
            ideal_partner_criteria: "ผู้หญิง 24-32 ชอบวิ่ง หรือรักกิจกรรมกลางแจ้ง ไม่สูบ".into(),
            tags: vec![
                "#running".into(),
                "#trail".into(),
                "#marathon".into(),
                "#fitness".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(24),
                max_age: Some(32),
                location: Some("Chiang Mai".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u25_aoi".into(),
            display_name: "Aoi".into(),
            age: 26,
            gender: Gender::Female,
            location: "Chiang Mai".into(),
            lifestyle_hobbies: "อ่านวรรณกรรม เขียนบันทึก ดื่มชา ทำเซรามิก #ceramics #reading".into(),
            personality_values: "ประณีต อ่อนไหว ซื่อสัตย์ ชื่นชอบความงามที่เรียบง่าย".into(),
            ideal_partner_criteria: "ผู้ชาย 25-33 เชียงใหม่ สุภาพ อารมณ์นิ่ง ไม่สูบบุหรี่".into(),
            tags: vec![
                "#reading".into(),
                "#ceramics".into(),
                "#art".into(),
                "#tea".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(25),
                max_age: Some(33),
                location: Some("Chiang Mai".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Never),
                ..Default::default()
            },
        },
        // 26-35: Phuket & Coastal Active
        UserProfileInput {
            user_id: "u26_pear".into(),
            display_name: "Pear".into(),
            age: 27,
            gender: Gender::Female,
            location: "Phuket".into(),
            lifestyle_hobbies: "เซิร์ฟบอร์ด Surf, Freediving ดำน้ำตัวเปล่า โยคะริมหาด #surf #freedive"
                .into(),
            personality_values: "สนุกสนาน คล่องแคล่ว รักสายลม แสงแดดและเกลียวคลื่น".into(),
            ideal_partner_criteria: "ผู้ชาย 26-35 ภูเก็ต เล่นเซิร์ฟหรือดำน้ำ รักทะเล ไม่สูบ".into(),
            tags: vec![
                "#surf".into(),
                "#freedive".into(),
                "#beach".into(),
                "#phuket".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(26),
                max_age: Some(35),
                location: Some("Phuket".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u27_boat".into(),
            display_name: "Boat".into(),
            age: 29,
            gender: Gender::Male,
            location: "Phuket".into(),
            lifestyle_hobbies: "แล่นเรือใบ ดำน้ำ Scuba ตกปลา ปิ้งย่างอาหารทะเล #sailing #scuba".into(),
            personality_values: "เปิดเผย มีความเป็นผู้ใหญ่ รักการผจญภัยทางทะเล".into(),
            ideal_partner_criteria: "ผู้หญิง 23-32 ชอบทะเล ไม่เมาเรือ ไม่สูบบุหรี่".into(),
            tags: vec![
                "#sailing".into(),
                "#scuba".into(),
                "#ocean".into(),
                "#phuket".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(23),
                max_age: Some(32),
                location: Some("Phuket".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u28_lisa".into(),
            display_name: "Lisa".into(),
            age: 25,
            gender: Gender::Female,
            location: "Phuket".into(),
            lifestyle_hobbies:
                "Hospitality, beachfront cafes, cocktail mixing, sunset yoga #cafe #wine".into(),
            personality_values: "Warm, bilingual, hospitable, optimistic and bubbly".into(),
            ideal_partner_criteria:
                "Male 25-33 in Phuket, loves good food and relaxed vibes, non-smoker".into(),
            tags: vec![
                "#phuket".into(),
                "#cafe".into(),
                "#wine".into(),
                "#yoga".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(25),
                max_age: Some(33),
                location: Some("Phuket".into()),
                intent: Some(Intent::Dating),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        // 29-52: Varied profiles covering distinct combinations of dealbreakers and interests
        UserProfileInput {
            user_id: "u29_pat".into(),
            display_name: "Pat".into(),
            age: 24,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ดูอนิเมะ เล่นเกมเกนชิน คอสเพลย์ อ่านมังงะ #anime #gaming #cosplay".into(),
            personality_values: "โอตาคุ น่ารัก พูดเก่งเรื่องการ์ตูน จริงใจ".into(),
            ideal_partner_criteria: "หนุ่ม 22-28 เข้าใจความชอบอนิเมะ เล่นเกมด้วยกัน ไม่สูบบุหรี่".into(),
            tags: vec![
                "#anime".into(),
                "#manga".into(),
                "#gaming".into(),
                "#cosplay".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(22),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::DoesNotMatter),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u30_arm".into(),
            display_name: "Arm".into(),
            age: 25,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ชอบอนิเมะ วันพีซ มังงะ เล่นเกม ต่อกันดั้ม #anime #gunpla #gaming".into(),
            personality_values: "ใจดี อารมณ์เย็น มีจินตนาการสูง ชอบของสะสม".into(),
            ideal_partner_criteria: "ผู้หญิง 20-27 คุยเรื่องอนิเมะกันรู้เรื่อง ไม่สูบ".into(),
            tags: vec!["#anime".into(), "#gaming".into(), "#manga".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(20),
                max_age: Some(27),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::DoesNotMatter),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u31_dao".into(),
            display_name: "Dao".into(),
            age: 27,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ทำเบเกอรี่ ขนมเค้ก สโคน กาแฟสเปเชียลตี้ #baking #foodie #coffee".into(),
            personality_values: "ใส่ใจรายละเอียด พิถีพิถัน ชอบดูแลคนรัก".into(),
            ideal_partner_criteria: "ผู้ชาย 25-32 อบอุ่น ทานเก่ง ชอบขนม ไม่สูบบุหรี่".into(),
            tags: vec![
                "#baking".into(),
                "#cooking".into(),
                "#foodie".into(),
                "#cafe".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(25),
                max_age: Some(32),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u32_ice".into(),
            display_name: "Ice".into(),
            age: 23,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เต้น K-pop Cover dance ฟังเพลงเกาหลี ไปคอนเสิร์ต #kpop #dance".into(),
            personality_values: "มีเอเนอร์จี้ สดใส ชอบเต้นและเข้าสังคม".into(),
            ideal_partner_criteria: "หนุ่ม 21-27 เข้าใจความติ่งเกาหลี ไปคอนเสิร์ตด้วยกัน".into(),
            tags: vec!["#kpop".into(), "#dance".into(), "#music".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(21),
                max_age: Some(27),
                location: Some("Bangkok".into()),
                intent: Some(Intent::Dating),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u33_pete".into(),
            display_name: "Pete".into(),
            age: 28,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เล่นกีตาร์ ร้องเพลง ทำเพลงอินดี้ ฟังแจ๊ส จิบค็อกเทล #music #cocktail".into(),
            personality_values: "มีเสน่ห์ อารมณ์ศิลปิน รับฟังคนอื่นเก่ง".into(),
            ideal_partner_criteria: "ผู้หญิง 23-30 มีรสนิยมเพลง คุยเรื่องศิลปะได้".into(),
            tags: vec![
                "#music".into(),
                "#guitar".into(),
                "#indie".into(),
                "#cocktail".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(23),
                max_age: Some(30),
                location: Some("Bangkok".into()),
                intent: Some(Intent::Dating),
                smoking: Some(HabitStatus::Socially),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u34_ploy_smoker".into(),
            display_name: "Ploy S.".into(),
            age: 24,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ไปคาเฟ่ ถ่ายรูป เล่นโยคะ สูบบุหรี่ไฟฟ้าเป็นประจำ #cafehopping #vape".into(),
            personality_values: "ชิลๆ ตรงไปตรงมา".into(),
            ideal_partner_criteria: "ใครก็ได้ที่รับคนสูบบุหรี่ได้".into(),
            tags: vec!["#cafehopping".into(), "#yoga".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(22),
                max_age: Some(30),
                location: Some("Bangkok".into()),
                intent: Some(Intent::Dating),
                smoking: Some(HabitStatus::Regularly), // DEALBREAKER TEST: Smoker
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u35_ken_older".into(),
            display_name: "Ken Sr.".into(),
            age: 38, // DEALBREAKER TEST: Too old for 22-26 query
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เพาะกาย ฟิตเนส เข้ายิม กินคลีน #gym #fitness".into(),
            personality_values: "มีวินัยสูง".into(),
            ideal_partner_criteria: "ผู้หญิงอายุ 22-28 ออกกำลังกาย".into(),
            tags: vec!["#gym".into(), "#fitness".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(22),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u36_sam_nonbinary".into(),
            display_name: "Sam".into(),
            age: 26,
            gender: Gender::NonBinary,
            location: "Bangkok".into(),
            lifestyle_hobbies:
                "Graphic design, art exhibition, boardgames, specialty tea #art #design".into(),
            personality_values: "Inclusive, creative, open-minded, thoughtful communicator".into(),
            ideal_partner_criteria: "Any gender 22-32, appreciates art and deep talks, non-smoker"
                .into(),
            tags: vec![
                "#art".into(),
                "#design".into(),
                "#boardgame".into(),
                "#queer".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Any),
                min_age: Some(22),
                max_age: Some(32),
                location: Some("Bangkok".into()),
                intent: Some(Intent::Friendship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u37_tim".into(),
            display_name: "Tim".into(),
            age: 29,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "วิ่งเทรลมาราธอน ซ้อมไตรกีฬา ปั่นจักรยานทางไกล #running #triathlon".into(),
            personality_values: "พลังอึด มุ่งมั่น มีความรับผิดชอบสูง".into(),
            ideal_partner_criteria: "ผู้หญิง 23-30 สายออกกำลังกายจริงจัง ไม่สูบ".into(),
            tags: vec!["#running".into(), "#triathlon".into(), "#fitness".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(23),
                max_age: Some(30),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u38_eve".into(),
            display_name: "Eve".into(),
            age: 24,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ทาสแมว 4 ตัว ชอบอยู่คอนโด ดูหนัง Netflix เล่นเกมชิลๆ #ทาสแมว #netflix"
                .into(),
            personality_values: "Introvert สบายๆ รักสัตว์มาก เป็นคนอบอุ่น".into(),
            ideal_partner_criteria: "ผู้ชาย 23-29 รักแมวเหมือนลูก เข้ากันได้ ไม่สูบบุหรี่".into(),
            tags: vec![
                "#ทาสแมว".into(),
                "#catlover".into(),
                "#introvert".into(),
                "#netflix".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(23),
                max_age: Some(29),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Never),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u39_pond".into(),
            display_name: "Pond".into(),
            age: 27,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "โปรแกรมเมอร์ เลี้ยงแมวสก็อตติช ดริปกาแฟที่บ้าน #tech #catlover #coffee"
                .into(),
            personality_values: "ใจดี สุภาพ รักสัตว์ ไม่ชอบที่เสียงดัง".into(),
            ideal_partner_criteria: "ผู้หญิง 22-28 ทาสแมว ชอบความสงบ ไม่สูบบุหรี่".into(),
            tags: vec![
                "#ทาสแมว".into(),
                "#coffee".into(),
                "#tech".into(),
                "#introvert".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(22),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Never),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u40_khemt".into(),
            display_name: "Khem".into(),
            age: 31,
            gender: Gender::Male,
            location: "Chiang Mai".into(),
            lifestyle_hobbies: "สถาปนิก วาดรูปแปลนบ้าน ทำสตูดิโอไม้ในเชียงใหม่ #architecture #art".into(),
            personality_values: "สุขุม อบอุ่น รักงานศิลป์และธรรมชาติ".into(),
            ideal_partner_criteria: "ผู้หญิง 23-32 อยู่เชียงใหม่ ชอบงานออกแบบ ไม่สูบบุหรี่".into(),
            tags: vec![
                "#art".into(),
                "#design".into(),
                "#chiangmai".into(),
                "#nature".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(23),
                max_age: Some(32),
                location: Some("Chiang Mai".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u41_bua".into(),
            display_name: "Bua".into(),
            age: 25,
            gender: Gender::Female,
            location: "Chiang Mai".into(),
            lifestyle_hobbies: "ทำร้านกาแฟ Slow bar คั่วกาแฟ เมล็ดแม่จันใต้ #coffee #slowlife".into(),
            personality_values: "ยิ้มง่าย อ่อนโยน เข้าถึงง่าย ชอบกลิ่นกาแฟยามเช้า".into(),
            ideal_partner_criteria: "หนุ่ม 25-33 เชียงใหม่ สุภาพ ไม่สูบบุหรี่".into(),
            tags: vec!["#coffee".into(), "#slowlife".into(), "#chiangmai".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(25),
                max_age: Some(33),
                location: Some("Chiang Mai".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u42_jack".into(),
            display_name: "Jack".into(),
            age: 28,
            gender: Gender::Male,
            location: "Phuket".into(),
            lifestyle_hobbies: "เล่น Surfskate, เล่นเวคบอร์ด ปาร์ตี้ริมหาด #surfskate #beach".into(),
            personality_values: "ไฮเปอร์ สายลุย เฟรนด์ลี่มาก เพื่อนเยอะ".into(),
            ideal_partner_criteria: "ผู้หญิง 22-30 ชอบกิจกรรมเอ็กซ์ตรีม สนุกสนาน".into(),
            tags: vec![
                "#beach".into(),
                "#surfskate".into(),
                "#phuket".into(),
                "#party".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(22),
                max_age: Some(30),
                location: Some("Phuket".into()),
                intent: Some(Intent::Dating),
                smoking: Some(HabitStatus::Socially),
                drinking: Some(HabitStatus::Regularly),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u43_noon".into(),
            display_name: "Noon".into(),
            age: 26,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ปีนหน้าผาจริง ถ้ำไร่เลย์ เดินป่าเขาช้างเผือก #climbing #hiking".into(),
            personality_values: "ใจเด็ด กล้าตัดสินใจ พึ่งพาตัวเองได้ดี".into(),
            ideal_partner_criteria: "ผู้ชาย 25-33 รักการปีนผา เดินป่า กิจกรรมกลางแจ้ง ไม่สูบ".into(),
            tags: vec!["#climbing".into(), "#hiking".into(), "#ปีนผา".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(25),
                max_age: Some(33),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u44_win".into(),
            display_name: "Win".into(),
            age: 27,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เล่นบอร์ดเกม Euro games, ทำโมเดล, สะสมหนังสือการ์ตูน #boardgame".into(),
            personality_values: "ฉลาด ตลกแบบเนิร์ด ซื่อสัตย์ ให้ความสำคัญกับเพื่อน".into(),
            ideal_partner_criteria: "ผู้หญิง 21-28 ชอบเล่นบอร์ดเกม คุยสนุก ไม่สูบบุหรี่".into(),
            tags: vec!["#boardgame".into(), "#บอร์ดเกม".into(), "#anime".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(21),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u45_sarah".into(),
            display_name: "Sarah".into(),
            age: 29,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies:
                "Expat teacher, loves cooking Thai food, cycling, weekend farmers market #cooking"
                    .into(),
            personality_values: "Warm-hearted, curious about culture, patient and kind".into(),
            ideal_partner_criteria:
                "Male 26-36 in Bangkok, non-smoker, enjoys good food and conversation".into(),
            tags: vec![
                "#cooking".into(),
                "#expat".into(),
                "#cycling".into(),
                "#foodie".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(26),
                max_age: Some(36),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u46_kenji".into(),
            display_name: "Kenji".into(),
            age: 30,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies:
                "Japanese expat, craft ramen, photography, listening to city pop #ramen #music"
                    .into(),
            personality_values: "Respectful, polite, quiet sense of humor".into(),
            ideal_partner_criteria: "Female 23-31, open-minded, loves food and culture, non-smoker"
                .into(),
            tags: vec![
                "#foodie".into(),
                "#photography".into(),
                "#music".into(),
                "#expat".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(23),
                max_age: Some(31),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u47_may".into(),
            display_name: "May".into(),
            age: 23,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "อ่านนิยายสืบสวน ปลูกแคคตัส อยู่กับแมวส้ม #ทาสแมว #reading".into(),
            personality_values: "เก็บตัวแต่คุยเก่งถ้าสนิท โลกส่วนตัวสูงแต่อบอุ่น".into(),
            ideal_partner_criteria: "ผู้ชาย 23-28 ทาสแมว ไม่สูบบุหรี่ ให้พื้นที่ส่วนตัว".into(),
            tags: vec![
                "#ทาสแมว".into(),
                "#catlover".into(),
                "#reading".into(),
                "#introvert".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(23),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Never),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u48_dew".into(),
            display_name: "Dew".into(),
            age: 26,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เวทเทรนนิ่ง ฟิตเนส คุมอาหาร นับมาโคร เล่นบาสเกตบอล #gym #fitness".into(),
            personality_values: "มุ่งมั่น มีวินัย ไม่ย่อท้อ ร่าเริง ชอบช่วยเหลือ".into(),
            ideal_partner_criteria: "ผู้หญิง 21-27 ดูแลรูปร่าง มีวินัย ไม่สูบบุหรี่".into(),
            tags: vec![
                "#gym".into(),
                "#fitness".into(),
                "#workout".into(),
                "#basketball".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(21),
                max_age: Some(27),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u49_aom".into(),
            display_name: "Aom".into(),
            age: 27,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "เข้ายิม พิลาทิส เล่นเวท วิ่งสวนเบญจกิติ #gym #pilates #fitness".into(),
            personality_values: "กระตือรือร้น ทัศนคติดี รักสุขภาพ".into(),
            ideal_partner_criteria: "ผู้ชาย 25-32 เข้ายิมเหมือนกัน รูปร่างดี ไม่สูบบุหรี่".into(),
            tags: vec![
                "#gym".into(),
                "#fitness".into(),
                "#pilates".into(),
                "#workout".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(25),
                max_age: Some(32),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u50_klao".into(),
            display_name: "Klao".into(),
            age: 25,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ชอบถ่ายรูปฟิล์ม เดินเล่นตลาดน้อย ตระเวนชิมกาแฟ #photography #cafehopping"
                .into(),
            personality_values: "สบายๆ มีรสนิยม ชอบความวินเทจ อารมณ์ดี".into(),
            ideal_partner_criteria: "ผู้หญิง 22-28 ชอบไปคาเฟ่ เป็นแบบให้ถ่ายรูป ไม่สูบ".into(),
            tags: vec!["#cafehopping".into(), "#photography".into(), "#cafe".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(22),
                max_age: Some(28),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u51_view".into(),
            display_name: "View".into(),
            age: 24,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "คาเฟ่ ถ่ายรูป ขนมหวาน แมวน่ารัก #cafe #ทาสแมว".into(),
            personality_values: "น่ารัก สดใส ขี้อ้อน ชอบของหวาน".into(),
            ideal_partner_criteria: "ผู้ชาย 24-30 ไม่สูบบุหรี่ ใจดี ตามใจ พาไปกินขนม".into(),
            tags: vec!["#cafe".into(), "#cafehopping".into(), "#ทาสแมว".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(24),
                max_age: Some(30),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
        UserProfileInput {
            user_id: "u52_oak".into(),
            display_name: "Oak".into(),
            age: 29,
            gender: Gender::Male,
            location: "Bangkok".into(),
            lifestyle_hobbies: "สุนัขบีเกิ้ล 2 ตัว วิ่งสวนสาธารณะ ทำอาหารเช้า #doglover #ทาสหมา".into(),
            personality_values: "รักครอบครัว ใจเย็น อบอุ่น มีความรับผิดชอบ".into(),
            ideal_partner_criteria: "ผู้หญิง 23-30 รักสุนัข ทาสหมา ทัศนคติดี ไม่สูบบุหรี่".into(),
            tags: vec!["#doglover".into(), "#ทาสหมา".into(), "#dogs".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Female),
                min_age: Some(23),
                max_age: Some(30),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        },
    ]
}

fn create_20_benchmark_queries() -> Vec<BenchmarkQuery> {
    vec![
        // Q1
        BenchmarkQuery {
            name: "Q01_BKK_Female_Cafe_Introvert_NonSmoker",
            query_text: "หาแฟน ผญ 22-26 ไม่สูบบุหรี่ ชอบไปคาเฟ่ introverted รักสัตว์ กทม",
            seeker_persona: "หนุ่ม 27 วิศวกร ชอบไปคาเฟ่เงียบๆ รักสัตว์",
            ground_truth_ids: vec!["u01_ploy", "u06_mew", "u51_view"],
        },
        // Q2
        BenchmarkQuery {
            name: "Q02_BKK_Female_Fitness_Gym_NonSmoker",
            query_text: "หาแฟน ผู้หญิง 22-28 ใน กทม เล่นเวท ฟิตเนส เข้ายิม ไม่สูบบุหรี่",
            seeker_persona: "หนุ่ม 27 เข้ายิมทุกวัน เพาะกาย รักสุขภาพ",
            ground_truth_ids: vec!["u02_faye", "u49_aom"],
        },
        // Q3
        BenchmarkQuery {
            name: "Q03_BKK_Female_Boardgame_Anime",
            query_text: "หาแฟน ผญ 22-28 ชอบเล่นบอร์ดเกม เล่นเกม หรือดูอนิเมะ ไม่สูบ กทม",
            seeker_persona: "26M programmer ชอบเล่นบอร์ดเกม ดูอนิเมะ",
            ground_truth_ids: vec!["u03_lin", "u29_pat"],
        },
        // Q4
        BenchmarkQuery {
            name: "Q04_BKK_Female_Doglover_Baking",
            query_text: "หาแฟน ผู้หญิง 24-28 รักสุนัข ทาสหมา ชอบทำขนม อบเบเกอรี่ ไม่สูบบุหรี่ Bangkok",
            seeker_persona: "28M เลี้ยงหมา ชอบทานขนม อบอุ่น",
            ground_truth_ids: vec!["u04_bow", "u31_dao"],
        },
        // Q5
        BenchmarkQuery {
            name: "Q05_BKK_Female_Climbing_Hiking",
            query_text: "ผู้หญิง 24-30 สายลุย ปีนผา เดินป่า รักธรรมชาติ ไม่สูบบุหรี่ กรุงเทพ",
            seeker_persona: "29M ปีนหน้าผาจำลอง วิ่งเทรล",
            ground_truth_ids: vec!["u07_june", "u43_noon"],
        },
        // Q6
        BenchmarkQuery {
            name: "Q06_BKK_Female_Scuba_Diving",
            query_text: "หาแฟน ผญ 26-32 ชอบดำน้ำ Scuba diving รักทะเล ไม่สูบบุหรี่ กทม",
            seeker_persona: "30M ครูสอนดำน้ำ รักทะเล",
            ground_truth_ids: vec!["u08_kwan"],
        },
        // Q7
        BenchmarkQuery {
            name: "Q07_BKK_Male_Fitness_Workout",
            query_text: "หาแฟน ผู้ชาย 24-30 ชอบออกกำลังกาย ฟิตเนส เล่นเวท ไม่สูบบุหรี่ Bangkok",
            seeker_persona: "สาว 25 เข้ายิม เล่นเวท รักสุขภาพ",
            ground_truth_ids: vec!["u11_ken", "u48_dew"],
        },
        // Q8
        BenchmarkQuery {
            name: "Q08_BKK_Male_Boardgame_Gamer",
            query_text: "หาแฟน ผช 24-30 เล่นบอร์ดเกม เล่นเกมคอนโซล คุยสนุก ไม่สูบบุหรี่ กทม",
            seeker_persona: "สาว 24 เล่นบอร์ดเกม ดูการ์ตูน",
            ground_truth_ids: vec!["u12_boss", "u44_win"],
        },
        // Q9
        BenchmarkQuery {
            name: "Q09_BKK_Male_Catlover_Coffee",
            query_text: "หาแฟน ผช 24-30 ทาสแมว ดริปกาแฟ รักความสงบ ไม่สูบบุหรี่ กรุงเทพ",
            seeker_persona: "สาว 24 มีแมว ชอบคาเฟ่สโลว์ไลฟ์",
            ground_truth_ids: vec!["u13_art", "u39_pond"],
        },
        // Q10
        BenchmarkQuery {
            name: "Q10_BKK_Male_Climbing_Outdoor",
            query_text: "ผู้ชาย 25-32 ปีนผาจำลอง Bouldering เดินป่า แคมป์ปิ้ง ไม่สูบบุหรี่ กทม",
            seeker_persona: "สาว 26 สายลุย ปีนหน้าผา",
            ground_truth_ids: vec!["u14_top"],
        },
        // Q11
        BenchmarkQuery {
            name: "Q11_BKK_Male_Expat_Tech",
            query_text: "English speaking expat male 27-35 in Bangkok, tech engineer, non-smoker, loves running",
            seeker_persona: "27F software professional in BKK",
            ground_truth_ids: vec!["u15_mark"],
        },
        // Q12
        BenchmarkQuery {
            name: "Q12_BKK_Male_Doglover",
            query_text: "หาแฟน ผช 24-30 ทาสหมา รักสุนัข ใจดี ไม่สูบบุหรี่ Bangkok",
            seeker_persona: "สาว 25 เลี้ยงน้องหมา อบอุ่น",
            ground_truth_ids: vec!["u16_nat", "u52_oak"],
        },
        // Q13
        BenchmarkQuery {
            name: "Q13_ChiangMai_Female_Art_Slowlife",
            query_text: "หาแฟน ผญ 22-28 เชียงใหม่ Chiang Mai วาดรูป ศิลปะ สโลว์ไลฟ์ ไม่สูบบุหรี่ ไม่ดื่ม",
            seeker_persona: "หนุ่ม 27 สถาปนิก เชียงใหม่ รักศิลปะ",
            ground_truth_ids: vec!["u21_mint", "u25_aoi"],
        },
        // Q14
        BenchmarkQuery {
            name: "Q14_ChiangMai_Male_Coffee_Travel",
            query_text: "หาแฟน ผช 26-32 เชียงใหม่ ชอบกาแฟ specialty coffee ขี่มอไซค์เที่ยวธรรมชาติ ไม่สูบ",
            seeker_persona: "สาว 25 ทำร้านกาแฟ เชียงใหม่",
            ground_truth_ids: vec!["u22_tar", "u40_khemt"],
        },
        // Q15
        BenchmarkQuery {
            name: "Q15_ChiangMai_Trail_Running",
            query_text: "คนรักการวิ่ง วิ่งเทรล ดอยสุเทพ เชียงใหม่ 24-32 ปี ไม่สูบบุหรี่",
            seeker_persona: "นักวิ่งมาราธอน เชียงใหม่",
            ground_truth_ids: vec!["u24_kla"],
        },
        // Q16
        BenchmarkQuery {
            name: "Q16_Phuket_Female_Surf_Ocean",
            query_text: "หาแฟน ผญ 24-30 ภูเก็ต Phuket เล่นเซิร์ฟ Surf หรือดำน้ำ รักทะเล ไม่สูบบุหรี่",
            seeker_persona: "หนุ่ม 29 เล่นเรือใบ ดำน้ำ ภูเก็ต",
            ground_truth_ids: vec!["u26_pear", "u28_lisa"],
        },
        // Q17
        BenchmarkQuery {
            name: "Q17_Phuket_Male_Sailing_Diving",
            query_text: "หาแฟน ผช 26-34 ภูเก็ต เล่นเรือใบ ดำน้ำ Scuba รักทะเล ไม่สูบบุหรี่",
            seeker_persona: "สาว 27 เล่นเซิร์ฟ ภูเก็ต",
            ground_truth_ids: vec!["u27_boat"],
        },
        // Q18
        BenchmarkQuery {
            name: "Q18_BKK_Female_Catlover_Introvert",
            query_text: "หาแฟน ผู้หญิง 22-26 ทาสแมว มีแมว introverted ไม่สูบบุหรี่ กทม",
            seeker_persona: "หนุ่ม 26 เลี้ยงแมว โปรแกรมเมอร์",
            ground_truth_ids: vec!["u01_ploy", "u06_mew", "u38_eve", "u47_may"],
        },
        // Q19
        BenchmarkQuery {
            name: "Q19_BKK_Female_Photography_Cafe",
            query_text: "หาแฟน ผญ 22-28 ชอบไปคาเฟ่ ถ่ายรูปกล้องฟิล์ม มินิมอล ไม่สูบบุหรี่ Bangkok",
            seeker_persona: "หนุ่ม 28 ชอบถ่ายภาพสตรีท คาเฟ่",
            ground_truth_ids: vec!["u01_ploy", "u06_mew", "u51_view"],
        },
        // Q20
        BenchmarkQuery {
            name: "Q20_BKK_Music_Concert_Wine",
            query_text: "ชอบฟังเพลงอินดี้ ไปงานคอนเสิร์ต จิบไวน์ ศิลปะ กทม 25-32 ปี",
            seeker_persona: "หนุ่ม 29 นักดนตรี ชอบเพลงอินดี้",
            ground_truth_ids: vec!["u05_grace", "u19_james", "u33_pete"],
        },
    ]
}

#[test]
#[ignore = "benchmark suite: run via npm run test:benchmark"]
fn test_rag_recall_benchmark_exceeds_90_percent() {
    println!("\n==========================================================================");
    println!(" HIGH-RECALL MULTI-ASPECT RAG & MATCHMAKING RETRIEVAL BENCHMARK SUITE");
    println!(" Comparing: Naive Single-Chunk vs Multi-Aspect Chunking + Hybrid RRF");
    println!("==========================================================================");

    let profiles = create_52_benchmark_profiles();
    let queries = create_20_benchmark_queries();

    assert!(
        profiles.len() >= 50,
        "Dataset must have at least 50 profiles"
    );
    assert_eq!(queries.len(), 20, "Must benchmark 20 complex queries");

    // Pre-build demographics map: user_id -> (age, gender, location)
    let mut demographics = HashMap::new();
    for p in &profiles {
        demographics.insert(p.user_id.clone(), (p.age, p.gender, p.location.clone()));
    }

    // --- Naive Setup ---
    // Concatenate all profile fields into 1 single unsegmented chunk per user
    struct NaiveProfile {
        user_id: String,
        _full_text: String,
        embedding: Vec<f32>,
    }

    let naive_profiles: Vec<NaiveProfile> = profiles
        .iter()
        .map(|p| {
            let full_text = format!(
                "User: {} Age: {} Gender: {:?} Location: {} Hobbies: {} Personality: {} Seeking: {} Tags: {:?}",
                p.display_name, p.age, p.gender, p.location, p.lifestyle_hobbies, p.personality_values, p.ideal_partner_criteria, p.tags
            );
            let embedding = generate_semantic_embedding(&full_text, &p.tags);
            NaiveProfile {
                user_id: p.user_id.clone(),
                _full_text: full_text,
                embedding,
            }
        })
        .collect();

    // --- Multi-Aspect Setup ---
    // Decompose each profile into 4 distinct aspect chunks with contextual prefixes and embeddings
    let mut all_multi_aspect_chunks: Vec<ProfileChunk> = Vec::new();
    for p in &profiles {
        let mut chunks = decompose_user_profile(p);
        for chunk in &mut chunks {
            chunk.embedding = Some(generate_semantic_embedding(
                &chunk.contextual_text,
                &chunk.hashtags,
            ));
        }
        all_multi_aspect_chunks.extend(chunks);
    }

    let planner = QueryPlanner::new();
    let engine = HybridRagEngine::new();

    let top_k = 10;
    let mut naive_recalls = Vec::new();
    let mut hybrid_recalls = Vec::new();

    println!(
        "\n{:<4} | {:<38} | {:<12} | {:<12} | {:<8}",
        "No.", "Query Name", "Naive Rec@10", "Hybrid Rec@10", "Status"
    );
    println!("{:-<80}", "");

    for (idx, q) in queries.iter().enumerate() {
        let gt_set: std::collections::HashSet<&str> = q.ground_truth_ids.iter().cloned().collect();

        // 1. Naive Retrieval: Single-chunk cosine similarity without hard filters or aspect decomposition
        let q_emb_naive = generate_semantic_embedding(q.query_text, &[]);
        let mut naive_scored: Vec<(String, f32)> = naive_profiles
            .iter()
            .map(|np| {
                let cos = HybridRagEngine::cosine_similarity(&q_emb_naive, &np.embedding);
                (np.user_id.clone(), cos)
            })
            .collect();

        naive_scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        naive_scored.truncate(top_k);

        let naive_retrieved: std::collections::HashSet<&str> =
            naive_scored.iter().map(|(uid, _)| uid.as_str()).collect();
        let naive_hits = naive_retrieved.intersection(&gt_set).count();
        let naive_recall = naive_hits as f32 / gt_set.len() as f32;
        naive_recalls.push(naive_recall);

        // 2. Multi-Aspect Hybrid RAG Retrieval:
        // Decompose query via QueryPlanner, apply hard filters, RRF, max-aspect boost, and 2-way rerank
        let plan = planner.plan_match_query(q.query_text, Some(q.seeker_persona));

        let mut query_embeddings = HashMap::new();
        for aspect_q in &plan.aspect_queries {
            query_embeddings.insert(
                aspect_q.aspect,
                generate_semantic_embedding(&aspect_q.query_text, &plan.expanded_tags),
            );
        }

        let hybrid_results = engine.retrieve_and_rerank(
            &plan,
            &all_multi_aspect_chunks,
            &query_embeddings,
            &demographics,
            top_k,
        );

        let hybrid_retrieved: std::collections::HashSet<&str> =
            hybrid_results.iter().map(|r| r.user_id.as_str()).collect();
        let hybrid_hits = hybrid_retrieved.intersection(&gt_set).count();
        let hybrid_recall = hybrid_hits as f32 / gt_set.len() as f32;
        hybrid_recalls.push(hybrid_recall);

        println!(
            "{:<4} | {:<38} | {:<12.1}% | {:<12.1}% | {:<8}",
            idx + 1,
            q.name,
            naive_recall * 100.0,
            hybrid_recall * 100.0,
            if hybrid_recall >= 0.90 {
                "PASS"
            } else {
                "CHECK"
            }
        );
    }

    let avg_naive: f32 = naive_recalls.iter().sum::<f32>() / naive_recalls.len() as f32;
    let avg_hybrid: f32 = hybrid_recalls.iter().sum::<f32>() / hybrid_recalls.len() as f32;

    println!("{:-<80}", "");
    println!("BENCHMARK SUMMARY:");
    println!(
        "Naive Single-Chunk Top-10 Recall: {:.2}%",
        avg_naive * 100.0
    );
    println!(
        "Multi-Aspect Hybrid RAG Top-10 Recall: {:.2}%",
        avg_hybrid * 100.0
    );
    println!(
        "Recall Improvement: +{:.2}%",
        (avg_hybrid - avg_naive) * 100.0
    );
    println!("==========================================================================\n");

    assert!(
        avg_hybrid >= 0.90,
        "Multi-Aspect Hybrid RAG must achieve >= 90% Recall, got: {:.2}%",
        avg_hybrid * 100.0
    );
    assert!(
        avg_hybrid > avg_naive,
        "Multi-Aspect Hybrid RAG must significantly outperform naive single-chunk baseline"
    );
}
