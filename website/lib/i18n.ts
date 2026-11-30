import { defineI18n } from "fumadocs-core/i18n";
import { uiTranslations } from "fumadocs-ui/i18n";

export const i18n = defineI18n({
  defaultLanguage: "en",
  languages: ["en", "vi"],
  parser: "dot",
});

export type Locale = "en" | "vi";

export function isLocale(value: string): value is Locale {
  return value === "en" || value === "vi";
}

export const translations = i18n
  .translations()
  .extend(uiTranslations())
  .add({
    en: { displayName: "English" },
    vi: {
      displayName: "Tiếng Việt",
      "Search(search trigger)": "Tìm tài liệu",
      "Search(search dialog)": "Tìm tài liệu",
      "Open Search(search trigger)(aria-label)": "Mở tìm kiếm",
      "Close Search(search dialog)(aria-label)": "Đóng tìm kiếm",
      "No results found(search dialog)": "Không tìm thấy kết quả",
      "Search failed(search dialog)": "Tìm kiếm thất bại",
      "On this page(table of contents)": "Trong trang này",
      "No Headings(table of contents)": "Không có tiêu đề",
      "Next Page(pagination)": "Trang tiếp theo",
      "Previous Page(pagination)": "Trang trước",
      "Open Sidebar(aria-label)": "Mở danh mục",
      "Open Sidebar(sidebar)(aria-label)": "Mở danh mục",
      "Close Sidebar(aria-label)": "Đóng danh mục",
      "Close Sidebar(sidebar)(aria-label)": "Đóng danh mục",
      "Skip to Content(skip link)": "Đến nội dung",
      "Copy Text(code block)(aria-label)": "Sao chép lệnh",
      "Copied Text(code block)(aria-label)": "Đã sao chép",
      "Copy Anchor Link(heading anchor)(aria-label)": "Sao chép liên kết",
      "Copied Anchor Link(heading anchor)(aria-label)": "Đã sao chép liên kết",
    },
  });
