# الاعتماديات

الأصل بلا حزم npm: Node.js، وWebView2، وEdge أو Chrome للتجربة، وبرامج الأعضاء.

| كان | صار |
|---|---|
| Node.js | Rust مع Tokio |
| WebView2 وHTML | Slint 1.19.1 |
| محرك التعابير في V8 | `regress` (نفس معيار ECMAScript) |
| `node --check` لفحص الكود | `oxc` |
| fetch | `reqwest` مع rustls |
| ملفات JSON | SQLite مضمّن (`rusqlite`) |
| `powershell` للصور والإشعارات | `image` و`windows-rs` |
| Markdown في المتصفح | `pulldown-cmark` و`syntect` |

يبقى مطلوباً على الجهاز: برامج الأعضاء الثلاثة لمن يستخدمها، ومتصفح Edge أو Chrome أو Brave لتجربة الصفحات فقط. Node مطلوب لبناء الإضافة، وليس لتشغيل التطبيق.
