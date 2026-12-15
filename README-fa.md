# MCPNexus

> زیرساخت محلی کنترل کامپیوتر برای ایجنت‌های هوش مصنوعی ابری، بر پایهٔ Model Context Protocol.

**MCPNexus** کامپیوتر واقعی کاربر را به مجموعه‌ای از ابزارهای قابل‌استفاده از طریق MCP تبدیل می‌کند. تحلیل و تصمیم‌گیری هوش مصنوعی در فضای ابری انجام می‌شود، اما اجرای کار روی سیستم خود کاربر است: دسکتاپ، Firefox، فایل‌ها، ترمینال، پردازش‌ها و سرویس‌های سیستم.

**هوش مصنوعی در Cloud می‌ماند؛ اجرای کار روی کامپیوتر خودت است.**

## وضعیت پروژه

**محدودهٔ محصول تأیید شده؛ پیاده‌سازی همچنان ادامه دارد.**

هستهٔ مشترک Rust، Daemon و IPC، Tool Registry، CLI، موتورهای اولیهٔ لینوکس، اتصال Sway، Cloudflare Worker و پل Relay، پردازشگر MCP JSON-RPC و نسخهٔ اولیهٔ داشبورد Tauri 2 پیاده‌سازی شده‌اند. داشبورد از IPC و Registry مشترک استفاده می‌کند، System Tray دارد و مدیریت ابزارها، وضعیت و Deploy کردن Cloudflare، گزارش‌ها و تنظیمات را پوشش می‌دهد. GitHub Actions برای بررسی فرمت، تست و Clippy مربوط به Rust، بررسی نوع و تست‌های Worker و سپس ساخت واقعی PKGBUILD در کانتینر Arch پیکربندی شده است. خروجی انتشار فقط پس از سبز شدن تمام مراحل پذیرفته می‌شود. پل Firefox WebExtension و Native Messaging، ابزارهای دسترس‌پذیری AT-SPI2 و مسیر اسکرول ydotool پیاده‌سازی شده‌اند و تست‌های پروتکل، کامپایل و بررسی نحوی JavaScript دارند. ابزارهای تغییردهنده به‌صورت پیش‌فرض محدودند و فعال‌کردن حالت اعتمادمند به تأیید صریح محلی نیاز دارد. اجرای واقعی در نشست SwayFX، یک نشست واقعی Firefox و ارتباط سرتاسری با Worker مستقرشده و MCP Client هنوز تأیید نشده است. اعتبارنامه‌های رله و MCP Client از هم جدا شده‌اند. هویت و لغو دسترسی مستقل برای هر کلاینت، مجوزدهی هر ابزار و اعتبارسنجی در نشست واقعی دسکتاپ هنوز از کارهای لازم پیش از انتشار هستند.

## MCPNexus چه اجزایی دارد؟

سه رابط اصلی از یک هستهٔ اجرایی مشترک استفاده می‌کنند:

- 🧩 **MCP:** ارائهٔ ابزارهای کامپیوتر محلی به کلاینت‌های هوش مصنوعی ابری.
- ⌨️ **CLI و TUI اختیاری:** مدیریت سرویس، ابزارها، Relay و اجرای بدون رابط گرافیکی.
- 🖥️ **داشبورد Tauri:** برنامهٔ دسکتاپ محلی برای مدیریت سرویس، ابزارها، اتصال‌ها، گزارش‌ها و System Tray.

MCPNexus خودش مدل هوش مصنوعی یا Agent محلی اجرا نمی‌کند.

## معماری در یک نگاه

۱. MCP Client ابری درخواست را از طریق Streamable HTTP به Worker اختصاصی کاربر می‌فرستد.
۲. Worker ترافیک Relay را به Durable Object هدایت می‌کند.
۳. Daemon محلی یک اتصال WebSocket خروجی به Relay نگه می‌دارد.
۴. Rust Core درخواست را با Tool Registry هماهنگ و به Engine مناسب تحویل می‌دهد.
۵. نتیجهٔ اجرای واقعی ابزار از همان مسیر به MCP Client برمی‌گردد.

هر کاربر منابع Cloudflare را در حساب خودش ایجاد می‌کند. پروژه به VPS مرکزی یا حساب Cloudflare مشترک MHDLabs وابسته نیست. Cloudflare واسطهٔ ارتباط است و ترافیک MCP از زیرساخت آن عبور می‌کند.

## پلتفرم نسخهٔ اول

**Arch Linux + SwayFX + Wayland + Firefox**

هدف اولیه همین محیط است. قابلیت‌های واقعی compositor، پروتکل‌های Wayland، Portal، Accessibility و Tray باید هنگام اجرا تشخیص داده شوند. در نسخهٔ اول وعدهٔ پشتیبانی عمومی از تمام توزیع‌ها و دسکتاپ‌ها نمی‌دهیم.

## محدودهٔ تأییدشده

| بخش | قابلیت‌ها |
| --- | --- |
| Rust Core | Daemon، تنظیمات، IPC، Tool Registry و اجرای ابزارها |
| Desktop | اسکرین‌شات، ماوس، کیبورد و مدیریت پنجره‌ها |
| Accessibility | درخت رابط کاربری و تعامل معنایی در صورت پشتیبانی |
| Firefox | نشست واقعی مرورگر، تب‌ها، صفحات و فرم‌ها |
| Files | مشاهده، خواندن، نوشتن، جست‌وجو و حذف |
| Terminal | اجرای فرمان و نشست تعاملی |
| Processes | مشاهده و مدیریت پردازش‌ها |
| System | اطلاعات سیستم، منابع و سرویس‌ها |
| Cloudflare | ساخت و Deploy منابع اختصاصی کاربر و مدیریت Relay |
| MCP | endpoint استاندارد، کشف ابزار و اجرای درخواست |
| CLI / TUI | مدیریت کامل و اجرای Headless |
| Dashboard | برنامهٔ محلی Tauri، Tray، وضعیت، ابزارها، اتصال‌ها و گزارش‌ها |

جزئیات و معیارهای پذیرش در [برنامهٔ اجرایی](docs/IMPLEMENTATION-PLAN.md) و [نقشهٔ راه](docs/ROADMAP.md) قرار دارند.

## اصول طراحی

- اجرای AI در Cloud و اجرای ابزارها روی کامپیوتر محلی.
- یک Rust Core مشترک برای CLI، TUI و داشبورد.
- مستقل بودن اجرای Headless از Tauri، WebKit و محیط گرافیکی.
- استفاده از MCP و اجزای کوچک و قابل‌جایگزینی.
- اولویت دادن به قابلیت‌های اصلی MVP و موکول کردن Hardening پیشرفته به بعد از تکمیل مسیرهای اصلی.
- اعلام صادقانهٔ وضعیت قابلیت‌ها و محدودیت‌های وابسته به پلتفرم.

## مستندات

- [Project Overview](docs/OVERVIEW.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Implementation Plan](docs/IMPLEMENTATION-PLAN.md)
- [Cloudflare Relay](docs/CLOUD-RELAY.md)
- [Features](docs/FEATURES.md)
- [MCP Tool Catalogue](docs/MCP-TOOLS.md)
- [Technical References](docs/REFERENCES.md)
- [Roadmap](docs/ROADMAP.md)
- [CLI](docs/CLI.md)
- [Dashboard](docs/DASHBOARD.md)
- [Firefox Integration](docs/FIREFOX.md)
- [Platform](docs/PLATFORM.md)
- [Development](docs/DEVELOPMENT.md)
- [Arch Packaging](docs/ARCH-PACKAGING.md)
- [Security and Production Readiness](docs/SECURITY.md)
- [Architecture Decisions](docs/DECISIONS.md)
- [Contributing](CONTRIBUTING.md)
- [English README](README.md)

## مجوز

MCPNexus تحت مجوز آزاد [MIT](LICENSE) منتشر می‌شود.
