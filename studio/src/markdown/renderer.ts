import MarkdownIt from "markdown-it";
import taskLists from "markdown-it-task-lists";
import hljs from "highlight.js";

let mdInstance: MarkdownIt | null = null;

function getMd(): MarkdownIt {
  if (!mdInstance) {
    mdInstance = new MarkdownIt({
      html: true,
      linkify: true,
      typographer: true,
      highlight(str: string, lang: string): string {
        if (lang && hljs.getLanguage(lang)) {
          try {
            const highlighted = hljs.highlight(str, {
              language: lang,
              ignoreIllegals: true,
            }).value;
            return `<pre class="hljs"><code>${highlighted}</code></pre>`;
          } catch {}
        }
        return `<pre class="hljs"><code>${mdInstance!.utils.escapeHtml(str)}</code></pre>`;
      },
    }).use(taskLists, { enabled: true, label: true, labelAfter: true });
  }
  return mdInstance;
}

export function renderMarkdown(text: string): string {
  return getMd().render(text);
}
