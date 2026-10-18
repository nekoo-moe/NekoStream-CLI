import {
  Sparkles,
  Zap,
  Compass,
  Smile,
  Wand2,
  GraduationCap,
  Heart,
  Flame,
  Coffee,
  Rocket,
  Ghost,
  Search,
  Eye,
  Trophy,
  Bot,
  Music,
  Crown,
  Gamepad2,
  Users,
  Brain,
  AlertCircle,
  Swords,
  Shield,
  Moon,
  Tv,
  EyeOff,
  UserCheck,
} from 'lucide-vue-next'

export interface GenreItem {
  name: string
  enName: string
  slug: string
  icon: any
  category: 'popular' | 'emotion' | 'action' | 'theme' | 'audience'
  isFeatured?: boolean
}

export const GENRE_CATEGORIES = [
  { id: 'all', label: 'Tất cả thể loại' },
  { id: 'popular', label: 'Phổ biến nhất' },
  { id: 'action', label: 'Hành động & Giả tưởng' },
  { id: 'emotion', label: 'Cảm xúc & Tâm lý' },
  { id: 'theme', label: 'Chủ đề & Đời sống' },
  { id: 'audience', label: 'Phân khúc khán giả' },
] as const

export const ALL_GENRES: GenreItem[] = [
  // Phổ biến (Top Featured)
  { name: 'Tất cả', enName: 'All', slug: 'all', icon: Sparkles, category: 'popular', isFeatured: true },
  { name: 'Hành Động', enName: 'Action', slug: 'hanh-dong', icon: Zap, category: 'popular', isFeatured: true },
  { name: 'Phiêu Lưu', enName: 'Adventure', slug: 'phieu-luu', icon: Compass, category: 'popular', isFeatured: true },
  { name: 'Hài Hước', enName: 'Comedy', slug: 'hai-huoc', icon: Smile, category: 'popular', isFeatured: true },
  { name: 'Huyền Ảo', enName: 'Fantasy', slug: 'phep-thuat', icon: Wand2, category: 'popular', isFeatured: true },
  { name: 'Tình Cảm', enName: 'Romance', slug: 'tinh-cam', icon: Heart, category: 'popular', isFeatured: true },
  { name: 'Isekai', enName: 'Isekai', slug: 'isekai', icon: Flame, category: 'popular', isFeatured: true },
  { name: 'Học Đường', enName: 'School', slug: 'truong-hoc', icon: GraduationCap, category: 'popular', isFeatured: true },
  { name: 'Đời Thường', enName: 'Slice of Life', slug: 'doi-thuong', icon: Coffee, category: 'popular', isFeatured: true },
  { name: 'Sci-Fi', enName: 'Sci-Fi', slug: 'sci-fi', icon: Rocket, category: 'popular', isFeatured: true },
  { name: 'Trinh Thám', enName: 'Mystery', slug: 'mystery', icon: Search, category: 'popular', isFeatured: true },
  { name: 'Kinh Dị', enName: 'Horror', slug: 'kinh-di', icon: Ghost, category: 'popular', isFeatured: true },

  // Hành động & Giả tưởng
  { name: 'Siêu Nhiên', enName: 'Supernatural', slug: 'sieu-nhien', icon: Eye, category: 'action' },
  { name: 'Võ Thuật', enName: 'Martial Arts', slug: 'martial-arts', icon: Swords, category: 'action' },
  { name: 'Mecha', enName: 'Mecha', slug: 'mecha', icon: Bot, category: 'action' },
  { name: 'Quân Đội', enName: 'Military', slug: 'quan-doi', icon: Shield, category: 'action' },
  { name: 'Ma Cà Rồng', enName: 'Vampire', slug: 'vampire', icon: Moon, category: 'action' },
  { name: 'Ác Quỷ', enName: 'Demons', slug: 'demons', icon: Flame, category: 'action' },
  { name: 'Tokusatsu', enName: 'Tokusatsu', slug: 'tokusatsu', icon: Shield, category: 'action' },

  // Cảm xúc & Tâm lý
  { name: 'Drama', enName: 'Drama', slug: 'drama', icon: Tv, category: 'emotion' },
  { name: 'Tâm Lý', enName: 'Psychological', slug: 'psychological', icon: Brain, category: 'emotion' },
  { name: 'Hồi Hộp', enName: 'Suspense', slug: 'hoi-hop', icon: AlertCircle, category: 'emotion' },

  // Chủ đề & Đời sống
  { name: 'Thể Thao', enName: 'Sports', slug: 'the-thao', icon: Trophy, category: 'theme' },
  { name: 'Âm Nhạc', enName: 'Music', slug: 'am-nhac', icon: Music, category: 'theme' },
  { name: 'Trò Chơi', enName: 'Game', slug: 'tro-choi', icon: Gamepad2, category: 'theme' },
  { name: 'Cổ Trang', enName: 'Historical Costume', slug: 'co-trang', icon: Crown, category: 'theme' },
  { name: 'Harem', enName: 'Harem', slug: 'harem', icon: Users, category: 'theme' },
  { name: 'Lịch Sử', enName: 'Historical', slug: 'lich-su', icon: Crown, category: 'theme' },
  { name: 'Ecchi', enName: 'Ecchi', slug: 'ecchi', icon: EyeOff, category: 'theme' },

  // Phân khúc khán giả
  { name: 'Shounen', enName: 'Shounen', slug: 'shounen', icon: Flame, category: 'audience' },
  { name: 'Seinen', enName: 'Seinen', slug: 'seinen', icon: UserCheck, category: 'audience' },
  { name: 'Shoujo', enName: 'Shoujo', slug: 'shoujo', icon: Sparkles, category: 'audience' },
]

export const FEATURED_GENRES = ALL_GENRES.filter((g) => g.isFeatured)

export function getGenreByLabel(label: string): GenreItem | undefined {
  return ALL_GENRES.find((g) => g.name.toLowerCase() === label.toLowerCase() || g.slug === label.toLowerCase())
}

