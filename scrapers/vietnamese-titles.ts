/**
 * Mapping of popular Vietnamese anime titles to their canonical
 * Japanese (Romaji) and English titles for AniList metadata enrichment.
 */

function toUnaccented(str: string): string {
  return str
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/g, 'd')
    .replace(/Đ/g, 'D')
    .toLowerCase()
    .replace(/[-_]+/g, ' ')
    .replace(/[^a-z0-9\s]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
}

export const VIETNAMESE_TITLE_MAP: Record<string, string> = {
  // Classic & Long-running
  'tham tu lung danh conan': 'Detective Conan, Meitantei Conan',
  'dao hai tac': 'One Piece',
  'vua hai tac': 'One Piece',
  'bay vien ngoc rong': 'Dragon Ball',
  'ngoc rong': 'Dragon Ball',
  'tho san ti hon': 'Hunter x Hunter',
  'hoi phap su': 'Fairy Tail',
  'cuon so tu than': 'Death Note',
  'su gia shinigami': 'Bleach',
  'cao thu bong ro': 'Slam Dunk',
  'vua bong chuyen': 'Haikyuu!!',
  'tuyen thu vo hinh': 'Kuroko no Basket',

  // Modern Shonen Hits
  'thanh guom diet quy': 'Kimetsu no Yaiba, Demon Slayer',
  'chu thuat hoi chien': 'Jujutsu Kaisen',
  'dai chien titan': 'Shingeki no Kyojin, Attack on Titan',
  'hoc vien sieu anh hung': 'Boku no Hero Academia, My Hero Academia',
  'quy cua': 'Chainsaw Man',
  'nguoi cua may': 'Chainsaw Man',
  'gia dinh diep vien': 'Spy x Family',
  'thang cap mot minh': 'Solo Leveling',
  'toi thang cap mot minh': 'Solo Leveling',
  'quai thu so 8': 'Kaiju No. 8',
  'nga quy tokyo': 'Tokyo Ghoul',

  // Isekai & Fantasy
  'chuyen sinh thanh slime': 'Tensei shitara Slime Datta Ken',
  'toi chuyen sinh thanh slime': 'Tensei shitara Slime Datta Ken',
  've chuyen sinh thanh slime': 'Tensei shitara Slime Datta Ken',
  'that nghiep chuyen sinh': 'Mushoku Tensei: Isekai Ittara Honki Dasu',
  'bat dau lai o the gioi khac': 'Re:Zero kara Hajimeru Isekai Seikatsu',
  'chua te bong toi': 'Kage no Jitsuryokusha ni Naritakute',
  'dao kiem than vuc': 'Sword Art Online',
  'that hinh dai toi': 'Nanatsu no Taizai, The Seven Deadly Sins',
  'lac vao the gioi game': 'Overlord',
  'khong co game thi khong co cuoc song': 'No Game No Life',
  'su troi day cua khien hiep si': 'Tate no Yuusha no Nariagari',
  'khien hiep si': 'Tate no Yuusha no Nariagari',

  // Drama, Romance, Slice of Life
  'dam cuoi dom dom': 'Hotaru no Yomeiri',
  'duoc su tu su': 'Kusuriya no Hitorigoto, The Apothecary Diaries',
  'phap su tien tang': 'Sousou no Frieren',
  'frieren phap su tien tang': 'Sousou no Frieren',
  'cuoc chien to tinh': 'Kaguya-sama wa Kokurasetai',
  'dua con cua than tuong': 'Oshi no Ko',
  'lop hoc am sat': 'Ansatsu Kyoushitsu, Assassination Classroom',
  'cuoc goi cua bong dem': 'Yofukashi no Uta, Call of the Night',

  // Donghua & Cultivation
  'dau la dai luc': 'Douluo Dalu, Soul Land',
  'the gioi hoan my': 'Wanmei Shijie, Perfect World',
  'tien nghich': 'Xian Ni, Renegade Immortal',
  'pham nhan tu tien': 'Fanren Xiu Xian Chuan',
  'toan chuc cao thu': 'Quan Zhi Gao Shou, The Kings Avatar',
}

/**
 * Given a title or slug, check if it matches a known Vietnamese anime title.
 * Returns the canonical Japanese/English title string if matched.
 */
export function lookupVietnameseTitle(rawTitle: string): string | undefined {
  if (!rawTitle) return undefined
  const clean = toUnaccented(rawTitle)
  if (!clean) return undefined

  // 1. Direct match
  if (VIETNAMESE_TITLE_MAP[clean]) {
    return VIETNAMESE_TITLE_MAP[clean]
  }

  // 2. Substring match (e.g. "Phim Thám Tử Lừng Danh Conan Tập 1" -> "tham tu lung danh conan")
  for (const [key, canonical] of Object.entries(VIETNAMESE_TITLE_MAP)) {
    if (clean.includes(key)) {
      return canonical
    }
  }

  return undefined
}

