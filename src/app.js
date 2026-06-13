/**
 * SuperTranslator - 前端交互逻辑
 *
 * 负责：用户输入处理、Tauri 命令调用、UI 状态管理、
 *       语言自动检测、翻译引擎切换、划词翻译接收
 */
// Tauri v2 withGlobalTauri: 所有 API 都在 window.__TAURI__.core 命名空间下
const tauriCore = window.__TAURI__?.core ?? {};
const invoke = tauriCore.invoke;
const listen = tauriCore.listen;

// ===== DOM 引用 =====
const el = {
  input: document.getElementById('input-text'),
  translateBtn: document.getElementById('translate-btn'),
  copyBtn: document.getElementById('copy-btn'),
  clearBtn: document.getElementById('clear-btn'),
  engineBadge: document.getElementById('engine-badge'),
  engineToggle: document.getElementById('engine-toggle'),
  langHint: document.getElementById('lang-hint'),
  charCount: document.getElementById('char-count'),
  resultPlaceholder: document.getElementById('result-placeholder'),
  resultContent: document.getElementById('result-content'),
  resultText: document.getElementById('result-text'),
  resultSource: document.getElementById('result-source'),
  resultTime: document.getElementById('result-time'),
  resultLoading: document.getElementById('result-loading'),
  loadingText: document.getElementById('loading-text'),
  statusText: document.getElementById('status-text'),
};

// ===== 状态 =====
let currentEngine = 'local';      // 'local' | 'cloud'  | 'auto'
let ollamaAvailable = false;
let lastTranslateTime = null;

// ===== 初始化 =====
async function init() {
  setStatus('正在检查翻译引擎...');
  // 检查 Ollama 状态
  try {
    if (invoke) {
      const status = await invoke('check_ollama_status');
      ollamaAvailable = status.available && status.model_ready;
      if (ollamaAvailable) {
        setEngine('local');
        setStatus('就绪 - 本地翻译');
      } else if (status.available) {
        setStatus('Ollama 已运行但模型未下载，使用云端翻译');
        setEngine('cloud');
      } else {
        setStatus('Ollama 未运行，使用云端翻译');
        setEngine('cloud');
      }
    } else {
      // 开发模式：无 Tauri 环境
      setStatus('开发模式 - Tauri 未连接');
      setEngine('cloud');
    }
  } catch (e) {
    console.log('Tauri 不可用，开发模式:', e);
    setStatus('开发模式');
    setEngine('cloud');
  }

  // 绑定事件
  el.input.addEventListener('input', onInput);
  el.input.addEventListener('keydown', onKeydown);
  el.translateBtn.addEventListener('click', () => doTranslate());
  el.copyBtn.addEventListener('click', copyResult);
  el.clearBtn.addEventListener('click', clearAll);
  el.engineToggle.addEventListener('click', toggleEngine);

  // 监听全局快捷键事件（来自 Tauri 后端）
  await setupShortcutListeners();

  // 自动聚焦输入框
  el.input.focus();
}

// ===== 快捷键监听 =====
async function setupShortcutListeners() {
  if (!listen) return;

  // 监听划词翻译事件：后端发送选中文本过来
  try {
    await listen('translate-selection', (event) => {
      if (event.payload && event.payload.text) {
        el.input.value = event.payload.text;
        onInput();
        doTranslate();
      }
    });
  } catch (e) {
    console.log('快捷键监听设置失败:', e);
  }
}

// ===== 输入处理 =====
function onInput() {
  const text = el.input.value;
  el.charCount.textContent = text.length;

  // 语言检测
  if (text.trim().length > 0) {
    const hasChinese = /[一-鿿]/.test(text);
    const hasEnglish = /[a-zA-Z]{2,}/.test(text);
    if (hasChinese && !hasEnglish) {
      el.langHint.textContent = '中文 → 英文';
    } else if (hasEnglish && !hasChinese) {
      el.langHint.textContent = '英文 → 中文';
    } else if (hasChinese && hasEnglish) {
      el.langHint.textContent = '混合文本';
    } else {
      el.langHint.textContent = '自动检测语言';
    }
  } else {
    el.langHint.textContent = '自动检测语言';
  }
}

function onKeydown(e) {
  // Ctrl+Enter: 强制云端翻译
  if (e.key === 'Enter' && e.ctrlKey) {
    e.preventDefault();
    doTranslate('cloud');
  }
  // Enter: 翻译（非中文输入法状态下）
  else if (e.key === 'Enter' && !e.isComposing) {
    e.preventDefault();
    doTranslate();
  }
  // Escape: 清空
  else if (e.key === 'Escape') {
    e.preventDefault();
    clearAll();
  }
}

// ===== 翻译逻辑 =====
async function doTranslate(forceEngine = null) {
  const text = el.input.value.trim();
  if (!text) return;

  // 决定使用哪个引擎
  let engine = forceEngine || currentEngine;
  if (engine === 'auto') {
    engine = ollamaAvailable ? 'local' : 'cloud';
  }

  // 显示加载状态
  showLoading(engine);
  setStatus(`翻译中... (${engine === 'local' ? '本地' : '云端'})`);

  const startTime = performance.now();

  try {
    let result;
    if (engine === 'local' && invoke) {
      try {
        result = await invoke('translate_local', { text });
      } catch (localErr) {
        // 本地翻译失败，自动兜底到云端
        console.warn('本地翻译失败，切换到云端:', localErr);
        setStatus('本地不可用，切换到云端...');
        showLoading('cloud');
        if (invoke) {
          result = await invoke('translate_cloud', { text });
        } else {
          result = await devTranslate(text);
        }
      }
    } else if (invoke) {
      result = await invoke('translate_cloud', { text });
    } else {
      // 开发模式：模拟翻译
      result = await devTranslate(text);
    }

    const elapsed = ((performance.now() - startTime) / 1000).toFixed(2);
    showResult(result, elapsed);
    setStatus('就绪');

    // 翻译成功后，如果本地可用，切换回本地引擎
    if (engine === 'cloud' && ollamaAvailable && !forceEngine) {
      setEngine('local');
    }
  } catch (err) {
    showError(err);
    setStatus('翻译失败');
  }
}

// ===== 开发模式模拟翻译 =====
async function devTranslate(text) {
  const hasChinese = /[一-鿿]/.test(text);
  await new Promise(resolve => setTimeout(resolve, 500));
  if (hasChinese) {
    return {
      text: `[DEV] English translation of: "${text}"`,
      source: 'cloud',
      success: true,
      error: null,
    };
  } else {
    return {
      text: `[DEV] 中文翻译: "${text}"`,
      source: 'cloud',
      success: true,
      error: null,
    };
  }
}

// ===== 引擎切换 =====
function setEngine(engine) {
  currentEngine = engine;
  if (engine === 'local') {
    el.engineBadge.textContent = '本地';
    el.engineBadge.className = 'badge badge-local';
  } else {
    el.engineBadge.textContent = '云端';
    el.engineBadge.className = 'badge badge-cloud';
  }
}

function toggleEngine() {
  if (currentEngine === 'local') {
    setEngine('cloud');
    setStatus('已切换到云端翻译 (DeepSeek)');
  } else {
    if (ollamaAvailable) {
      setEngine('local');
      setStatus('已切换到本地翻译 (HY-MT1.5)');
    } else {
      setStatus('Ollama 不可用，无法切换到本地');
    }
  }
}

// ===== UI 状态管理 =====
function showLoading(engine) {
  el.resultPlaceholder.style.display = 'none';
  el.resultContent.style.display = 'none';
  el.resultLoading.style.display = 'flex';
  el.loadingText.textContent = engine === 'local' ? '本地翻译中...' : '云端翻译中...';
  el.translateBtn.disabled = true;
  el.copyBtn.disabled = true;
}

function showResult(result, elapsed) {
  el.resultLoading.style.display = 'none';
  el.resultContent.style.display = 'block';
  el.resultPlaceholder.style.display = 'none';

  el.resultText.textContent = result.text;
  el.resultSource.textContent = result.source === 'local' ? '本地模型' : 'DeepSeek 云端';
  el.resultSource.className = 'result-source ' + result.source;
  el.resultTime.textContent = `${elapsed}s`;
  lastTranslateTime = new Date();

  el.translateBtn.disabled = false;
  el.copyBtn.disabled = false;
}

function showError(err) {
  el.resultLoading.style.display = 'none';
  el.resultContent.style.display = 'block';
  el.resultPlaceholder.style.display = 'none';

  el.resultText.textContent = `翻译失败: ${err}`;
  el.resultSource.textContent = '错误';
  el.resultSource.className = 'result-source cloud';
  el.resultTime.textContent = '';

  el.translateBtn.disabled = false;
  el.copyBtn.disabled = true;
}

function setStatus(msg) {
  el.statusText.textContent = msg;
}

// ===== 复制和清空 =====
async function copyResult() {
  const text = el.resultText.textContent;
  if (!text) return;

  try {
    await navigator.clipboard.writeText(text);
    const original = el.copyBtn.textContent;
    el.copyBtn.textContent = '已复制!';
    setStatus('结果已复制到剪贴板');
    setTimeout(() => {
      el.copyBtn.textContent = original;
    }, 1500);
  } catch (e) {
    setStatus('复制失败，请手动复制');
  }
}

function clearAll() {
  el.input.value = '';
  el.resultContent.style.display = 'none';
  el.resultLoading.style.display = 'none';
  el.resultPlaceholder.style.display = 'block';
  el.langHint.textContent = '自动检测语言';
  el.charCount.textContent = '0';
  el.copyBtn.disabled = true;
  lastTranslateTime = null;
  el.input.focus();
  setStatus('就绪');
}

// ===== 启动 =====
document.addEventListener('DOMContentLoaded', init);
