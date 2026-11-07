const API = "http://127.0.0.1:8080";

async function loginUser(phoneNumber) {
  const r1 = await fetch(`${API}/api/auth/otp/request`, {
    method: "POST",
    headers: {"Content-Type": "application/json"},
    body: JSON.stringify({phone: phoneNumber})
  });
  const b1 = await r1.json();
  const r2 = await fetch(`${API}/api/auth/otp/verify`, {
    method: "POST",
    headers: {"Content-Type": "application/json"},
    body: JSON.stringify({phone: phoneNumber, code: b1.demo_code})
  });
  const b2 = await r2.json();
  return {token: b2.token, user: b2.user};
}

async function createPersona(session, selfPrompt, partnerPrompt) {
  const headers = {
    "Content-Type": "application/json",
    "Authorization": `Bearer ${session.token}`
  };
  const rExtract = await fetch(`${API}/v2/persona/extract`, {
    method: "POST",
    headers,
    body: JSON.stringify({
      self_prompt: selfPrompt,
      partner_prompt: partnerPrompt,
      adult_confirmed: true
    })
  });
  const draft = await rExtract.json();
  if (!draft.draft_id) {
    console.error("Failed to extract:", draft);
    return null;
  }
  const rConfirm = await fetch(`${API}/v2/persona/confirm`, {
    method: "POST",
    headers,
    body: JSON.stringify({draft_id: draft.draft_id})
  });
  return await rConfirm.json();
}

async function main() {
  console.log("Seeding diverse personas into hastag database...");

  const candidates = [
    {
      name: "อรุณ (Arun)",
      phone: "+66810010001",
      self: "เราชื่ออรุณ อายุ 28 เพศชาย อยู่ไทย จบวิศวกรรมซอฟต์แวร์ ชอบดื่ม natural wine และ specialty coffee มาก วันหยุดชอบไปปีนผา bouldering อ่านหนังสือ เลี้ยงแมวสีส้ม 2 ตัว ไม่สูบบุหรี่ MBTI คือ INTP",
      partner: "อยากเจอคนที่รักแมว คุยเรื่องหนังสือ ศิลปะ ดื่มกาแฟหรือไวน์ด้วยกันได้ ไม่สูบบุหรี่"
    },
    {
      name: "นิรันดร์ (Niran)",
      phone: "+66810010002",
      self: "ชื่อนิรันดร์ อายุ 30 เพศชาย อยู่กรุงเทพ ทำงานด้าน Creative Director ชอบคราฟต์เบียร์ IPA และกาแฟดริป ชอบฟังเพลงแจ๊ส เดินป่า แคมป์ปิ้ง รักสัตว์ ไม่สูบบุหรี่ MBTI ENFP",
      partner: "อยากเจอคนสบาย ๆ มี aesthetic ในการใช้ชีวิต ชอบเที่ยว outdoor รักแมวหรือหมา ไม่สูบบุหรี่"
    },
    {
      name: "กร (Korn - Smoker Dealbreaker)",
      phone: "+66810010003",
      self: "ชื่อกร อายุ 29 เพศชาย อยู่ไทย ทำงานการตลาด ชอบดื่มกาแฟ เที่ยวบาร์ ดนตรีสด สูบบุหรี่บ้างเวลาสังสรรค์ MBTI ESTP",
      partner: "หาเพื่อนเที่ยว ดื่มกาแฟ พูดคุยสบาย ๆ"
    },
    {
      name: "มีนา (Meena)",
      phone: "+66810010004",
      self: "เราชื่อมีนา อายุ 26 เพศหญิง อยู่เชียงใหม่ เป็นบาริสต้าและนักวาดภาพประกอบ รักแมว ชอบทำอาหาร ดื่มกาแฟและชาเขียวมัทฉะ อ่านวรรณกรรม ไม่สูบบุหรี่ MBTI ISFP",
      partner: "ชอบคนที่อบอุ่น ใจเย็น รักสัตว์ ชอบงานศิลปะและกาแฟ ไม่สูบบุหรี่"
    },
    {
      name: "แทน (Tan)",
      phone: "+66810010005",
      self: "ชื่อแทน อายุ 29 เพศชาย อยู่ไทย สถาปนิก ชอบเดินดูสถาปัตยกรรม พิพิธภัณฑ์ ดื่มไวน์แดงและ specialty coffee ชอบวิ่งมาราธอน ไม่สูบบุหรี่ MBTI INTJ",
      partner: "อยากเจอคนที่คุยเรื่องดีไซน์หรือศิลปะได้ ชอบดื่มไวน์หรือกาแฟ มีไลฟ์สไตล์สุขภาพ ไม่สูบบุหรี่"
    }
  ];

  for (const c of candidates) {
    try {
      const session = await loginUser(c.phone);
      await createPersona(session, c.self, c.partner);
      console.log(`Seeded: ${c.name}`);
    } catch (e) {
      console.error(`Error seeding ${c.name}:`, e.message);
    }
  }

  console.log("Seeding completed successfully!");
}

main().catch(console.error);
