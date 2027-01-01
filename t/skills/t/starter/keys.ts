// vim keys. mark reachable elements with data-item. load once from the layout:
// <script>import '../keys';</script>
const items = () => [...document.querySelectorAll<HTMLElement>('[data-item]')];
const typing = (t: EventTarget | null) =>
  t instanceof HTMLElement && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName));

let lastG = 0;

addEventListener('keydown', (e) => {
  if (e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented) return;
  if (typing(e.target)) {
    if (e.key === 'Escape') (e.target as HTMLElement).blur();
    return;
  }
  const list = items();
  const at = list.indexOf(document.activeElement as HTMLElement);
  const go = (i: number) => {
    list[Math.max(0, Math.min(i, list.length - 1))]?.focus();
    e.preventDefault();
  };
  if (e.key === 'j') go(at + 1);
  else if (e.key === 'k') go(at < 0 ? 0 : at - 1);
  else if (e.key === 'G') go(list.length - 1);
  else if (e.key === 'g') {
    if (e.timeStamp - lastG < 500) go(0);
    lastG = e.timeStamp;
  } else if (e.key === 'H') history.back();
  else if (e.key === 'L') history.forward();
  else if (e.key === '/') {
    const search = document.querySelector<HTMLElement>('[type=search]');
    if (search) {
      search.focus();
      e.preventDefault();
    }
  }
});
