#!/usr/bin/env node
/**
 * scripts/generate-thai-200.mjs
 *
 * Deterministic dataset of 200 fictional Thai young-adult test users
 * (100 male / 100 female, ages 20-40) for exercising the FairFace ONNX
 * visual-archetype pipeline with realistic local appearance diversity:
 *
 *   ตี๋ / หมวย   (Chinese-Thai, fair)      -> expected FairFace "East Asian"
 *   เข้ม / น้ำผึ้ง (Thai, tan)             -> expected FairFace "Southeast Asian"
 *   ฝรั่ง        (Western)                 -> expected FairFace "White"
 *   ลูกครึ่ง     (Thai-Western mixed)      -> ambiguous on purpose
 *
 * Outputs:
 *   data/thai200/users.json  - full user records (profile + persona prompts + photo slot)
 *   data/thai200/grids.json  - 3x3 portrait-grid specs for image generation
 *
 * Usage: node scripts/generate-thai-200.mjs
 */

import { mkdir, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const OUT_DIR = resolve(process.cwd(), 'data/thai200');
const SEED = 20261112;
const TODAY = { year: 2026, month: 11, day: 12 };

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a |= 0; a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const rand = mulberry32(SEED);
const pick = (arr) => arr[Math.floor(rand() * arr.length)];
const pickN = (arr, n) => {
  const copy = [...arr];
  const out = [];
  while (out.length < n && copy.length) out.push(copy.splice(Math.floor(rand() * copy.length), 1)[0]);
  return out;
};
const chance = (p) => rand() < p;
const int = (lo, hi) => lo + Math.floor(rand() * (hi - lo + 1));

// ---------------------------------------------------------------------------
// Appearance categories: gender-balanced, weighted toward how urban Thai
// dating apps actually look (Chinese-Thai and tan Thai majority, some Western
// and mixed). 100 per gender.
// ---------------------------------------------------------------------------
const CATEGORIES = [
  { key: 'tee',      gender: 'male',   label: 'ตี๋',      count: 30, expectedRace: 'East Asian',      appearanceSelf: 'หนุ่มตี๋',       appearanceWant: 'หนุ่มตี๋' },
  { key: 'khem',     gender: 'male',   label: 'เข้ม',     count: 40, expectedRace: 'Southeast Asian', appearanceSelf: 'หนุ่มคมเข้ม',    appearanceWant: 'หนุ่มผิวแทนคมเข้ม' },
  { key: 'farangM',  gender: 'male',   label: 'ฝรั่ง',    count: 15, expectedRace: 'White',           appearanceSelf: 'หนุ่มฝรั่ง',     appearanceWant: 'หนุ่มฝรั่ง' },
  { key: 'lukM',     gender: 'male',   label: 'ลูกครึ่ง', count: 15, expectedRace: null,              appearanceSelf: 'หนุ่มลูกครึ่ง',  appearanceWant: 'หนุ่มลูกครึ่ง' },
  { key: 'muay',     gender: 'female', label: 'หมวย',     count: 30, expectedRace: 'East Asian',      appearanceSelf: 'สาวหมวย',        appearanceWant: 'สาวหมวย' },
  { key: 'nampueng', gender: 'female', label: 'น้ำผึ้ง',  count: 40, expectedRace: 'Southeast Asian', appearanceSelf: 'สาวผิวสีน้ำผึ้ง', appearanceWant: 'สาวผิวแทน' },
  { key: 'farangF',  gender: 'female', label: 'ฝรั่ง',    count: 15, expectedRace: 'White',           appearanceSelf: 'สาวฝรั่ง',       appearanceWant: 'สาวฝรั่ง' },
  { key: 'lukF',     gender: 'female', label: 'ลูกครึ่ง', count: 15, expectedRace: null,              appearanceSelf: 'สาวลูกครึ่ง',    appearanceWant: 'สาวลูกครึ่ง' },
];

const UNIVERSITIES = [
  { name: 'จุฬาลงกรณ์มหาวิทยาลัย', short: 'จุฬา', province: 'กรุงเทพมหานคร', weight: 12, faculties: ['วิศวกรรมศาสตร์', 'พาณิชยศาสตร์และการบัญชี', 'อักษรศาสตร์', 'นิเทศศาสตร์', 'สถาปัตยกรรมศาสตร์', 'รัฐศาสตร์', 'วิทยาศาสตร์', 'ครุศาสตร์'] },
  { name: 'มหาวิทยาลัยธรรมศาสตร์', short: 'ธรรมศาสตร์', province: 'กรุงเทพมหานคร', weight: 10, faculties: ['บริหารธุรกิจ', 'เศรษฐศาสตร์', 'นิติศาสตร์', 'วารสารศาสตร์', 'รัฐศาสตร์', 'สังคมสงเคราะห์ศาสตร์', 'ศิลปศาสตร์'] },
  { name: 'มหาวิทยาลัยมหิดล', short: 'มหิดล', province: 'กรุงเทพมหานคร', weight: 9, faculties: ['แพทยศาสตร์', 'พยาบาลศาสตร์', 'เภสัชศาสตร์', 'วิทยาศาสตร์', 'เทคโนโลยีสารสนเทศและการสื่อสาร', 'บริหารธุรกิจ'] },
  { name: 'มหาวิทยาลัยเกษตรศาสตร์', short: 'เกษตรศาสตร์', province: 'กรุงเทพมหานคร', weight: 9, faculties: ['วิศวกรรมศาสตร์', 'บริหารธุรกิจ', 'เศรษฐศาสตร์', 'เกษตร', 'ประมง', 'อุตสาหกรรมเกษตร', 'วนศาสตร์'] },
  { name: 'มหาวิทยาลัยเชียงใหม่', short: 'เชียงใหม่', province: 'เชียงใหม่', weight: 7, faculties: ['วิศวกรรมศาสตร์', 'แพทยศาสตร์', 'บริหารธุรกิจ', 'มนุษยศาสตร์', 'วิทยาศาสตร์', 'ศิลปศาสตร์'] },
  { name: 'มหาวิทยาลัยขอนแก่น', short: 'ขอนแก่น', province: 'ขอนแก่น', weight: 6, faculties: ['วิศวกรรมศาสตร์', 'แพทยศาสตร์', 'บริหารธุรกิจ', 'ศึกษาศาสตร์', 'วิทยาศาสตร์'] },
  { name: 'มหาวิทยาลัยศรีนครินทรวิโรฒ', short: 'มศว', province: 'กรุงเทพมหานคร', weight: 5, faculties: ['ศึกษาศาสตร์', 'มนุษยศาสตร์', 'บริหารธุรกิจ', 'ศิลปกรรมศาสตร์'] },
  { name: 'สถาบันเทคโนโลยีพระจอมเกล้าเจ้าคุณทหารลาดกระบัง', short: 'ลาดกระบัง', province: 'กรุงเทพมหานคร', weight: 5, faculties: ['วิศวกรรมศาสตร์', 'เทคโนโลยีสารสนเทศ', 'สถาปัตยกรรมศาสตร์'] },
  { name: 'มหาวิทยาลัยศิลปากร', short: 'ศิลปากร', province: 'กรุงเทพมหานคร', weight: 4, faculties: ['มัณฑนศิลป์', 'โบราณคดี', 'อักษรศาสตร์', 'บริหารธุรกิจ', 'จิตรกรรมและประติมากรรม'] },
  { name: 'มหาวิทยาลัยรังสิต', short: 'รังสิต', province: 'ปทุมธานี', weight: 3, faculties: ['นิเทศศาสตร์', 'บริหารธุรกิจ', 'การออกแบบ', 'ดิจิทัลอาร์ต'] },
  { name: 'มหาวิทยาลัยกรุงเทพ', short: 'กรุงเทพ', province: 'กรุงเทพมหานคร', weight: 3, faculties: ['นิเทศศาสตร์', 'บริหารธุรกิจ', 'ดิจิทัลมีเดีย'] },
  { name: 'มหาวิทยาลัยอัสสัมชัญ', short: 'เอแบค', province: 'กรุงเทพมหานคร', weight: 3, faculties: ['บริหารธุรกิจ', 'อักษรศาสตร์', 'นิเทศศาสตร์'] },
  { name: 'มหาวิทยาลัยหอการค้าไทย', short: 'หอการค้า', province: 'กรุงเทพมหานคร', weight: 3, faculties: ['บริหารธุรกิจ', 'บัญชี', 'เศรษฐศาสตร์', 'การท่องเที่ยว'] },
  { name: 'มหาวิทยาลัยเทคโนโลยีพระจอมเกล้าธนบุรี', short: 'บางมด', province: 'กรุงเทพมหานคร', weight: 3, faculties: ['วิศวกรรมศาสตร์', 'เทคโนโลยีสารสนเทศ'] },
  { name: 'มหาวิทยาลัยสงขลานครินทร์', short: 'สงขลานครินทร์', province: 'สงขลา', weight: 3, faculties: ['วิศวกรรมศาสตร์', 'แพทยศาสตร์', 'วิทยาการจัดการ'] },
  { name: 'มหาวิทยาลัยเทคโนโลยีสุรนารี', short: 'สุรนารี', province: 'นครราชสีมา', weight: 2, faculties: ['วิศวกรรมศาสตร์', 'วิทยาศาสตร์', 'บริหารธุรกิจ'] },
  { name: 'มหาวิทยาลัยบูรพา', short: 'บูรพา', province: 'ชลบุรี', weight: 2, faculties: ['วิทยาการสารสนเทศ', 'บริหารธุรกิจ', 'วิทยาศาสตร์'] },
  { name: 'มหาวิทยาลัยนเรศวร', short: 'นเรศวร', province: 'พิษณุโลก', weight: 2, faculties: ['แพทยศาสตร์', 'วิทยาศาสตร์', 'ศึกษาศาสตร์'] },
  { name: 'มหาวิทยาลัยแม่ฟ้าหลวง', short: 'แม่ฟ้าหลวง', province: 'เชียงราย', weight: 2, faculties: ['การจัดการ', 'วิทยาศาสตร์', 'ศิลปศาสตร์'] },
  { name: 'มหาวิทยาลัยราชภัฏสวนสุนันทา', short: 'สวนสุนันทา', province: 'กรุงเทพมหานคร', weight: 2, faculties: ['บริหารธุรกิจ', 'มนุษยศาสตร์', 'ศิลปกรรมศาสตร์'] },
  { name: 'มหาวิทยาลัยเทคโนโลยีราชมงคลธัญบุรี', short: 'ราชมงคลธัญบุรี', province: 'ปทุมธานี', weight: 2, faculties: ['วิศวกรรมศาสตร์', 'บริหารธุรกิจ', 'ศิลปกรรมศาสตร์'] },
];
const UNI_POOL = UNIVERSITIES.flatMap((u) => Array(u.weight).fill(u));

const FARANG_EDUCATION = [
  'มหาวิทยาลัยอัสสัมชัญ (หลักสูตรอินเตอร์)', 'จุฬาลงกรณ์มหาวิทยาลัย (หลักสูตรนานาชาติ)',
  'มหาวิทยาลัยธรรมศาสตร์ (หลักสูตรอินเตอร์)', 'มหาวิทยาลัยเชียงใหม่ (หลักสูตรนานาชาติ)',
  'University of Melbourne', 'University of Manchester', 'UCLA',
  'University of Queensland', "King's College London", 'University of Amsterdam',
];

const NICKNAMES = {
  tee: ['ภูมิ', 'เจ', 'เต้', 'บอส', 'วิน', 'กาย', 'อาร์ต', 'โอม', 'ต้า', 'เชน', 'คิม', 'ฮัน', 'จุน', 'ซัน', 'เติร์ก', 'ปัน', 'ภัทร', 'ธน', 'ก้อง', 'ภพ', 'เพลิน', 'ติณ', 'อัคร', 'ชิน', 'ยิว', 'ยู', 'ทาย', 'ทิน', 'เจต', 'ธาม'],
  khem: ['แมน', 'บอย', 'โต', 'เล็ก', 'หมู', 'แบน', 'บอล', 'แบงค์', 'เบียร์', 'โบ๊ท', 'ดิน', 'โดม', 'เอก', 'ฟลุ๊ค', 'กร', 'ฮาร์ท', 'ไอซ์', 'เจมส์', 'เกมส์', 'โจ', 'กอล์ฟ', 'ขุน', 'คิว', 'ลีโอ', 'มาร์ค', 'มิก', 'นัท', 'นิว', 'โอ๊ค', 'ปาล์ม', 'พี', 'พอล', 'ปอน', 'ร็อค', 'ซิว', 'สกาย', 'ต้อม', 'ต้น', 'ตูน', 'อั๋น'],
  farangM: ['Alex', 'Sam', 'Jordan', 'Max', 'Leo', 'Noah', 'Ethan', 'Liam', 'Oliver', 'Lucas', 'Mason', 'Daniel', 'James', 'Ryan', 'Tyler'],
  lukM: ['มาร์คัส', 'อเล็กซ์', 'แดน', 'ดาเนียล', 'ไมค์', 'ทอม', 'นิค', 'แซม', 'โจเอล', 'เอเดน', 'โนอาห์', 'ลูคัส', 'มิกกี้', 'เรย์', 'ซีซั่น'],
  muay: ['เหมย', 'หลิน', 'ซิน', 'อิง', 'อิม', 'เอิง', 'แอลลี่', 'โบว์', 'บี', 'เบล', 'เบนซ์', 'ใบเฟิร์น', 'ฟ้า', 'ฝน', 'จ๊ะจ๋า', 'จิน', 'เชอรี่', 'ดาว', 'ดรีม', 'เอ็ม', 'ฝ้าย', 'เฟิร์น', 'แก้ม', 'จีจี้', 'ไอซ์', 'จ๋า', 'จอย', 'ครีม', 'ลิลลี่', 'มะปราง'],
  nampueng: ['แนน', 'นัท', 'ออม', 'อ้อม', 'แอม', 'แอน', 'บัว', 'ชมพู่', 'ดาว', 'ดา', 'ฝ้าย', 'เฟิร์น', 'กิ๊ก', 'กุ้ง', 'หวาน', 'เจน', 'จ๋า', 'จอย', 'แคน', 'ขวัญ', 'ลิน', 'เมย์', 'มุก', 'นก', 'นุ่น', 'น้ำ', 'นินิว', 'ออย', 'แพรว', 'พิม', 'พลอย', 'ปริม', 'ริน', 'รุ้ง', 'ส้ม', 'ฝน', 'ตาล', 'ต้อม', 'ทับทิม', 'วาว'],
  farangF: ['Emma', 'Olivia', 'Ava', 'Sophia', 'Mia', 'Charlotte', 'Amelia', 'Harper', 'Evelyn', 'Luna', 'Chloe', 'Grace', 'Zoe', 'Lily', 'Hannah'],
  lukF: ['มิย่า', 'นาตาลี', 'ซาร่า', 'มาเรีย', 'อลิซซ่า', 'เอมม่า', 'โซเฟีย', 'ลูน่า', 'คลอเอ', 'เกรซ', 'ลิลลี่', 'มีอา', 'คาริสา', 'ดาเนียล่า', 'อิซาเบลล่า'],
};
const SURNAMES = ['วัฒนกุล', 'ศรีสุข', 'จันทร์เพ็ญ', 'ทองดี', 'สุขสวัสดิ์', 'ใจดี', 'รักไทย', 'พรหมมา', 'แก้วมณี', 'บุญมี', 'ชูใจ', 'ดำรงชัย', 'พูลสุข', 'มั่นคง', 'ศรีสมบัติ', 'วงศ์สุวรรณ', 'เทพากร', 'นาคสุข', 'อินทรีย์', 'อ่อนละมุน', 'ศิริวัฒน์', 'จันทรา', 'ปัญญาวุฒิ', 'รัตนกุล', 'สวัสดิ์ดี'];
const FARANG_SURNAMES = ['Miller', 'Smith', 'Johnson', 'Brown', 'Wilson', 'Taylor', 'Anderson', 'Thomas', 'White', 'Harris', 'Clark', 'Lewis', 'Walker', 'Hall', 'Young'];

const MBTI = ['INTJ', 'INTP', 'ENTJ', 'ENTP', 'INFJ', 'INFP', 'ENFJ', 'ENFP', 'ISTJ', 'ISFJ', 'ESTJ', 'ESFJ', 'ISTP', 'ISFP', 'ESTP', 'ESFP'];
const MBTI_LINES = {
  INTJ: 'วางแผนเก่ง ชอบคิดเป็นระบบ อยู่ด้วยแล้วมั่นคง', INTP: 'ช่างคิด ช่างสงสัย ชอบคุยเรื่องลึก ๆ',
  ENTJ: 'ตัดสินใจเด็ดขาด เป็นผู้นำโดยธรรมชาติ', ENTP: 'ชอบถกไอเดียใหม่ ๆ กวนนิด ๆ แต่มีเหตุผล',
  INFJ: 'อ่อนโยน เข้าใจคนลึกซึ้ง ใส่ใจรายละเอียดเล็ก ๆ', INFP: 'โรแมนติก ยึดมั่นในอุดมการณ์ ชอบศิลปะ',
  ENFJ: 'อบอุ่น ดูแลคนรอบข้างเก่ง เป็นที่พึ่งของเพื่อน ๆ', ENFP: 'ร่าเริง เข้ากับคนง่าย ชอบลองอะไรใหม่ ๆ',
  ISTJ: 'จริงจัง มีระเบียบ ตรงต่อเวลาเสมอ', ISFJ: 'ใจดี จำวันสำคัญของทุกคนได้ ไม่เคยลืม',
  ESTJ: 'จัดการทุกอย่างเป๊ะ เป็นคนพึ่งได้', ESFJ: 'เข้าสังคมเก่ง จัดปาร์ตี้เป็นที่หนึ่งของกลุ่ม',
  ISTP: 'เงียบ ๆ แต่ลงมือทำเก่ง ชอบซ่อมชอบประดิษฐ์', ISFP: 'มีจิตใจศิลปิน อ่อนไหว ชอบความสวยงาม',
  ESTP: 'ลุย ๆ ชอบความท้าทาย อยู่ด้วยไม่มีวันเบื่อ', ESFP: 'สดใส เป็นเอนเตอร์เทนเนอร์ของกลุ่มเพื่อน',
};

const HOBBIES = ['คาเฟ่ฮอปปิ้ง', 'ฟิตเนส', 'วิ่ง', 'โยคะ', 'ปีนผา', 'ดำน้ำ', 'แคมป์ปิ้ง', 'ถ่ายรูปฟิล์ม', 'ดูหนัง', 'ฟังเพลง', 'ไปดูคอนเสิร์ต', 'อ่านหนังสือ', 'วาดรูป', 'ทำอาหาร', 'ทำขนม', 'เลี้ยงแมว', 'เลี้ยงหมา', 'ปลูกต้นไม้', 'บอร์ดเกม', 'เล่นเกม', 'ปั่นจักรยาน', 'ต่อยมวย', 'เต้น', 'ร้องเพลง', 'เล่นกีตาร์', 'เที่ยวทะเล', 'เดินป่า', 'เดินตลาดนัด', 'ช้อปปิ้ง', 'ดูซีรีส์', 'K-pop', 'อนิเมะ', 'ฟุตบอล', 'แบดมินตัน', 'เซิร์ฟสเก็ต', 'ดื่มดริปกาแฟ', 'คราฟต์เบียร์', 'ไหว้พระทำบุญ', 'งานอาสา', 'สตรีมเกม'];

const OCCUPATIONS_WORK = ['Software Engineer', 'Data Analyst', 'UX/UI Designer', 'Graphic Designer', 'Digital Marketing', 'Content Creator', 'พยาบาล', 'แพทย์', 'เภสัชกร', 'สัตวแพทย์', 'ครู', 'อาจารย์มหาวิทยาลัย', 'วิศวกรโยธา', 'สถาปนิก', 'นักบัญชี', 'พนักงานธนาคาร', 'HR', 'Sales', 'ทนายความ', 'ข้าราชการ', 'พนักงานออฟฟิศ', 'เจ้าของร้านคาเฟ่', 'เจ้าของร้านค้าออนไลน์', 'ช่างภาพ', 'Fitness Trainer', 'นักดนตรี', 'เชฟ', 'บาริสต้า', 'แอร์โฮสเตส', 'มัคคุเทศก์', 'นักวิจัย', 'Product Manager', 'Startup Founder', 'Freelance Translator', 'Event Organizer', 'สตรีมเมอร์', 'ช่างทำขนม', 'Florist', 'ช่างสัก', 'ตำรวจ', 'นักบิน'];
const OCCUPATIONS_FARANG = ['English Teacher', 'Expat Engineer', 'Digital Nomad', 'Dive Instructor', 'Hotel Manager', 'NGO Worker', 'Software Developer', 'Photographer', 'Muay Thai Coach', 'University Lecturer', 'Chef & Restaurant Owner', 'Travel Blogger'];

const PETS = ['เลี้ยงแมว 2 ตัว', 'เลี้ยงหมาโกลเด้น 1 ตัว', 'เลี้ยงแมวชื่อถุงทอง', 'เลี้ยงหมาพันธุ์ไทยหลังอาน', 'อยากเลี้ยงแมวมากแต่คอนโดไม่ให้เลี้ยง', 'มีแมวอ้วน 1 ตัวเป็นเจ้าบ้าน'];
const LIFESTYLE = ['ไม่สูบบุหรี่ ดื่มสังคมบ้าง', 'ไม่สูบไม่ดื่ม ดูแลสุขภาพมาก', 'ดื่มคราฟต์เบียร์วันหยุด ไม่สูบบุหรี่', 'ออกกำลังกายประจำ กินคลีน', 'สายมูเตลู ชอบไหว้พระขอพร', 'ติ่งเกาหลี ฟัง K-pop ทุกวัน', 'สายเกม ตีป้อมทุกคืน', 'ชอบเที่ยวต่างจังหวัดเดือนละครั้ง', 'ทำงานหนักแต่ให้เวลากับตัวเองเสมอ', 'เป็นคนนอนดึก ตื่นสายวันเสาร์'];

const INTENTS = [
  { key: 'serious', weight: 5, want: 'อยากคบจริงจัง มองหาความสัมพันธ์ระยะยาว', line: 'อยากคบจริงจังถ้าคลิกกัน' },
  { key: 'dating', weight: 3, want: 'หาคนคุย ๆ เดตกันก่อน', line: 'ขอค่อย ๆ คุยกันไปก่อน ไม่รีบ' },
  { key: 'friendship', weight: 2, want: 'อยากหาเพื่อนใหม่ที่มีความชอบเหมือนกัน', line: 'เริ่มจากมิตรภาพก่อนก็ได้' },
];
const INTENT_POOL = INTENTS.flatMap((i) => Array(i.weight).fill(i));

const DEALBREAKERS = ['ต้องไม่สูบบุหรี่', 'ขอคนไม่สูบบุหรี่เท่านั้น', 'ต้องไม่ดื่มหนัก', 'ขอคนที่ให้เวลากับความสัมพันธ์', 'ต้องรักสัตว์'];

const FARANG_UNI_SHORT = {
  'มหาวิทยาลัยอัสสัมชัญ (หลักสูตรอินเตอร์)': 'เอแบค',
  'จุฬาลงกรณ์มหาวิทยาลัย (หลักสูตรนานาชาติ)': 'จุฬา',
  'มหาวิทยาลัยธรรมศาสตร์ (หลักสูตรอินเตอร์)': 'ธรรมศาสตร์',
  'มหาวิทยาลัยเชียงใหม่ (หลักสูตรนานาชาติ)': 'เชียงใหม่',
  'University of Melbourne': 'เมลเบิร์น',
  'University of Manchester': 'แมนเชสเตอร์',
  'UCLA': 'ยูซีแอลเอ',
  'University of Queensland': 'ควีนส์แลนด์',
  "King's College London": 'คิงส์คอลเลจ',
  'University of Amsterdam': 'อัมสเตอร์ดัม',
};

function pickUniversity(cat) {
  if (cat.key === 'farangM' || cat.key === 'farangF') {
    const name = pick(FARANG_EDUCATION);
    return { name, short: FARANG_UNI_SHORT[name], province: 'กรุงเทพมหานคร', faculties: ['หลักสูตรนานาชาติ'] };
  }
  return pick(UNI_POOL);
}

function buildUser(cat, idxInCat, globalIdx, gridId, cell, ageBand) {
  const gender = cat.gender;
  const isFemale = gender === 'female';
  const nick = NICKNAMES[cat.key][idxInCat % NICKNAMES[cat.key].length];
  const surname = cat.key.startsWith('farang')
    ? pick(FARANG_SURNAMES)
    : cat.key.startsWith('luk') && chance(0.5)
      ? pick(FARANG_SURNAMES) : pick(SURNAMES);
  const displayName = `${nick} ${surname}`;
  const age = int(ageBand[0], ageBand[1]);
  const birthYear = TODAY.year - age;
  const birthDate = `${birthYear}-${String(int(1, 10)).padStart(2, '0')}-${String(int(1, 28)).padStart(2, '0')}`;
  const uni = pickUniversity(cat);
  const faculty = pick(uni.faculties);
  const student = age <= 22 && chance(0.8);
  const education = student
    ? `กำลังศึกษา คณะ${faculty} ${uni.name}`
    : `คณะ${faculty} ${uni.name}`;
  const occupation = student
    ? pick(['นักศึกษา', 'นักศึกษา (พาร์ทไทม์บาริสต้า)', 'นักศึกษา (สตรีมเมอร์)', 'นักศึกษา (ช่างภาพฝึกงาน)'])
    : cat.key.startsWith('farang') ? pick(OCCUPATIONS_FARANG) : pick(OCCUPATIONS_WORK);
  const hobbies = pickN(HOBBIES, int(3, 6));
  const mbti = MBTI[(globalIdx * 7 + idxInCat) % 16];
  const intent = pick(INTENT_POOL);
  const province = chance(0.75) ? uni.province : pick(['กรุงเทพมหานคร', 'นนทบุรี', 'ชลบุรี', 'ภูเก็ต', 'เชียงใหม่', 'ขอนแก่น']);
  const pet = chance(0.45) ? pick(PETS) : null;
  const lifestyle = pick(LIFESTYLE);
  const genderWord = isFemale ? 'ผู้หญิง' : 'ผู้ชาย';
  const eduClause = student ? `กำลังเรียนที่${uni.name}` : `จบจาก${uni.name}`;

  // "XจากY" clause lets the demo parser capture appearance + education nodes.
  const appearanceClause = `เพื่อน ๆ บอกว่าเป็น${cat.appearanceSelf}จาก${uni.short}`;

  const selfPrompt = [
    `ชื่อ ${nick} อายุ ${age} ปี ${genderWord} โสด อยู่${province} ประเทศไทย`,
    `${eduClause} คณะ${faculty} ปัจจุบันทำงานเป็น ${occupation}`,
    `เป็นคนแบบ ${mbti} ${MBTI_LINES[mbti]}`,
    `ชอบ${hobbies.slice(0, 3).join(' ')} และ${hobbies.slice(3).join(' ') || 'ดูหนัง'}`,
    pet ? pet : '',
    appearanceClause,
    lifestyle,
  ].filter(Boolean).join(' ');

  // Partner prompt: ~55% carry an explicit appearance preference so the
  // visual-archetype matching path gets exercised too.
  const oppositeCats = CATEGORIES.filter((c) => c.gender !== gender);
  const wantCat = pick(oppositeCats);
  const hasAppearancePref = chance(0.55);
  const appearancePref = hasAppearancePref
    ? (chance(0.5)
      ? `ชอบ${wantCat.appearanceWant}จาก${pick(UNIVERSITIES).short}`
      : `ขอ${wantCat.appearanceWant} ${wantCat.key.startsWith('farang') ? 'สายฝอ' : wantCat.expectedRace === 'East Asian' ? 'สายเกา' : 'สายสปอร์ต'}`)
    : '';
  const eduPref = chance(0.3) ? `จบจาก${pick(UNIVERSITIES).short}` : '';
  const sharedHobby = pick(hobbies);
  const hobbyPref = `ถ้าชอบ${sharedHobby}เหมือนกันจะดีมาก`;
  const dealbreaker = pick(DEALBREAKERS);
  const ageLo = Math.max(18, age - int(2, 6));
  const ageHi = Math.min(50, age + int(2, 6));
  const partnerPrompt = [
    `${intent.want} อายุช่วง ${ageLo}-${ageHi} ปี`,
    appearancePref, eduPref, hobbyPref, dealbreaker, intent.line,
  ].filter(Boolean).join(' ');

  const preferences = [
    `ชอบคน${pick(['อารมณ์ดี', 'มีเหตุผล', 'อบอุ่น', 'ตลก', 'จริงใจ', 'รักครอบครัว'])}`,
    hasAppearancePref ? appearancePref : '',
    dealbreaker,
    `สนใจ${hobbies.slice(0, 2).join('และ')}`,
  ].filter(Boolean).join(' ');

  const seq = String(globalIdx + 1).padStart(3, '0');
  const id = `${isFemale ? 'f' : 'm'}${seq}`;
  return {
    id,
    email: `thai200.${id}@hastag.test`,
    password: 'HastagThai200!',
    phone: `+6681${String(1000000 + globalIdx)}`,
    display_name: displayName,
    nickname: nick,
    gender,
    age,
    birth_date: birthDate,
    country: 'Thailand',
    province,
    status: 'โสด',
    education,
    university: uni.name,
    faculty,
    occupation,
    hobbies,
    mbti,
    intent: intent.key,
    preferences,
    self_prompt: selfPrompt,
    partner_prompt: partnerPrompt,
    look: { category: cat.key, label: cat.label, expected_race: cat.expectedRace },
    photo: { grid: gridId, cell, file: `data/thai200/photos/${id}.jpg` },
  };
}

// ---------------------------------------------------------------------------
// Build grids (3x3 = 9 portraits each) and assign users to cells.
// Age bands rotate per grid so faces roughly match declared ages.
// ---------------------------------------------------------------------------
const AGE_BANDS = [[20, 26], [27, 33], [34, 40]];
const users = [];
const grids = [];
let globalIdx = 0;
let maleCount = 0;
let femaleCount = 0;

for (const cat of CATEGORIES) {
  let remaining = cat.count;
  let gridNum = 0;
  while (remaining > 0) {
    gridNum += 1;
    const gridId = `${cat.key}-g${gridNum}`;
    const band = AGE_BANDS[(gridNum - 1) % AGE_BANDS.length];
    const cells = Math.min(9, remaining);
    grids.push({
      id: gridId,
      category: cat.key,
      label: cat.label,
      gender: cat.gender,
      age_band: band,
      cells_used: cells,
      expected_race: cat.expectedRace,
      image_file: `data/thai200/grids/${gridId}.png`,
    });
    for (let cell = 0; cell < cells; cell++) {
      const idxInCat = cat.count - remaining + cell;
      const user = buildUser(cat, idxInCat, globalIdx, gridId, cell, band);
      // keep ids gender-sequential: m001..m100 / f001..f100
      if (cat.gender === 'male') { maleCount += 1; user.id = `m${String(maleCount).padStart(3, '0')}`; }
      else { femaleCount += 1; user.id = `f${String(femaleCount).padStart(3, '0')}`; }
      user.email = `thai200.${user.id}@hastag.test`;
      user.photo.file = `data/thai200/photos/${user.id}.jpg`;
      users.push(user);
      globalIdx += 1;
    }
    remaining -= cells;
  }
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------
const errors = [];
if (users.length !== 200) errors.push(`expected 200 users, got ${users.length}`);
const males = users.filter((u) => u.gender === 'male').length;
const females = users.filter((u) => u.gender === 'female').length;
if (males !== 100 || females !== 100) errors.push(`gender split ${males}/${females}, expected 100/100`);
for (const u of users) {
  if (u.age < 20 || u.age > 40) errors.push(`${u.id}: age ${u.age} out of range`);
  if (new Set([u.email, u.phone]).size !== 2) errors.push(`${u.id}: dup contact`);
  if (!u.hobbies.length || u.hobbies.length > 30) errors.push(`${u.id}: hobbies count`);
  for (const field of ['display_name', 'status', 'education', 'gender', 'occupation', 'preferences', 'country']) {
    const bytes = Buffer.byteLength(u[field], 'utf8');
    if (!u[field].trim() || bytes > 1000) errors.push(`${u.id}: field ${field} invalid (${bytes} bytes)`);
  }
  for (const h of u.hobbies) if (Buffer.byteLength(h, 'utf8') > 100) errors.push(`${u.id}: hobby too long`);
  if (u.self_prompt.length < 3 || u.self_prompt.length > 6000) errors.push(`${u.id}: self_prompt length`);
  if (u.partner_prompt.length > 6000) errors.push(`${u.id}: partner_prompt length`);
}
if (new Set(users.map((u) => u.email)).size !== 200) errors.push('duplicate emails');
if (new Set(users.map((u) => u.phone)).size !== 200) errors.push('duplicate phones');
if (new Set(users.map((u) => u.display_name)).size < 195) errors.push('too many duplicate display names');
if (errors.length) {
  console.error('Dataset validation failed:\n' + errors.join('\n'));
  process.exit(1);
}

await mkdir(OUT_DIR, { recursive: true });
await mkdir(resolve(OUT_DIR, 'grids'), { recursive: true });
await mkdir(resolve(OUT_DIR, 'photos'), { recursive: true });
await writeFile(resolve(OUT_DIR, 'users.json'), JSON.stringify(users, null, 2) + '\n');
await writeFile(resolve(OUT_DIR, 'grids.json'), JSON.stringify(grids, null, 2) + '\n');

const byCat = {};
for (const u of users) byCat[u.look.label] = (byCat[u.look.label] || 0) + 1;
const byUni = {};
for (const u of users) byUni[u.university] = (byUni[u.university] || 0) + 1;
const ages = users.map((u) => u.age);
console.log('✅ Thai-200 dataset generated');
console.log(`   users: ${users.length} (male ${males} / female ${females})`);
console.log(`   age: ${Math.min(...ages)}-${Math.max(...ages)}, mean ${(ages.reduce((a, b) => a + b, 0) / ages.length).toFixed(1)}`);
console.log(`   looks: ${JSON.stringify(byCat)}`);
console.log(`   universities: ${Object.keys(byUni).length}`);
console.log(`   grids: ${grids.length} (3x3 portraits, ${grids.reduce((a, g) => a + g.cells_used, 0)} cells used)`);
console.log(`   output: ${OUT_DIR}`);