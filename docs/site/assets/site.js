/* mathtype-rs 主页的小幅增强。
   内容在脚本关闭时完整可读：截图是普通链接，命令始终可见。 */
(() => {
  const dialog = document.getElementById('lightbox');
  const dialogImage = document.getElementById('lightbox-image');
  const closeButton = dialog ? dialog.querySelector('[data-close]') : null;
  let lastTrigger = null;

  document.querySelectorAll('[data-lightbox]').forEach((trigger) => {
    trigger.addEventListener('click', (event) => {
      if (!dialog || typeof dialog.showModal !== 'function') {
        return;
      }
      event.preventDefault();
      lastTrigger = trigger;
      const full = trigger.getAttribute('data-full') || trigger.getAttribute('href');
      if (dialogImage && full) {
        dialogImage.src = full;
        dialogImage.alt = trigger.getAttribute('data-alt') || '';
      }
      dialog.showModal();
      if (closeButton) {
        closeButton.focus();
      }
    });
  });

  if (closeButton && dialog) {
    closeButton.addEventListener('click', () => dialog.close());
  }

  if (dialog) {
    dialog.addEventListener('click', (event) => {
      if (event.target === dialog) {
        dialog.close();
      }
    });
    dialog.addEventListener('close', () => {
      if (lastTrigger) {
        lastTrigger.focus();
      }
    });
  }

  document.querySelectorAll('[data-copy]').forEach((button) => {
    button.addEventListener('click', async () => {
      const scope = button.closest('.code-block, .cmd, .install-command') || document;
      const code = scope.querySelector('code');
      const status = scope.querySelector('.copy-status');
      const text = code ? code.textContent.trim() : '';
      if (!text) {
        return;
      }
      try {
        await navigator.clipboard.writeText(text);
        if (status) {
          status.textContent = '已复制';
        } else {
          button.textContent = '已复制';
        }
      } catch (error) {
        if (status) {
          status.textContent = '复制失败，请手动选中命令复制。';
        } else {
          button.textContent = '复制失败，请手动选中命令复制';
        }
        if (code && window.getSelection) {
          const range = document.createRange();
          range.selectNodeContents(code);
          const selection = window.getSelection();
          selection.removeAllRanges();
          selection.addRange(range);
        }
      }
      window.setTimeout(() => {
        if (status) {
          status.textContent = '';
        } else {
          button.textContent = '复制';
        }
      }, 4000);
    });
  });
})();
