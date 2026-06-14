/*
 * SuperTranslator · 现代简约对话框 — 前端交互
 * --------------------------------------------------
 * 仅使用云端 DeepSeek 翻译。
 * 负责：用户输入、Tauri 命令调用、UI 状态、语言检测、
 *      置顶切换、划词翻译接收
 *
 * 文案风格：保持桌面工具的简洁、直接和低干扰。
 */

// Tauri v2: 全局 API 都在 window.__TAURI__.core 命名空间下
const tauriCore = window.__TAURI__?.core ?? {};
const tauriEvent = window.__TAURI__?.event ?? {};
const invoke = tauriCore.invoke;
const listen = tauriEvent.listen ?? tauriCore.listen;

// ===== DOM 引用 =====
const el = {
  input: document.getElementById('input-text'),
  translateBtn: document.getElementById('translate-btn'),
  copyBtn: document.getElementById('copy-btn'),
  clearBtn: document.getElementById('clear-btn'),
  pinToggle: document.getElementById('pin-toggle'),
  dialogHeader: document.querySelector('.dialog-header'),
  settingsBtn: document.getElementById('settings-btn'),
  modelSelect: document.getElementById('model-select'),
  currentModelLabel: document.getElementById('current-model-label'),
  settingsModal: document.getElementById('settings-modal'),
  settingsClose: document.getElementById('settings-close'),
  settingsModelList: document.getElementById('settings-model-list'),
  settingsForm: document.getElementById('settings-form'),
  settingsName: document.getElementById('settings-name'),
  settingsBaseUrl: document.getElementById('settings-base-url'),
  settingsApiKey: document.getElementById('settings-api-key'),
  settingsModelName: document.getElementById('settings-model-name'),
  settingsAdd: document.getElementById('settings-add'),
  settingsDelete: document.getElementById('settings-delete'),
  langHint: document.getElementById('lang-hint'),
  charCount: document.getElementById('char-count'),
  sourceLang: document.getElementById('source-lang'),
  targetLang: document.getElementById('target-lang'),
  resultArea: document.getElementById('result-area'),
  resultPlaceholder: document.getElementById('result-placeholder'),
  resultContent: document.getElementById('result-content'),
  resultText: document.getElementById('result-text'),
  resultSource: document.getElementById('result-source'),
  resultSep: document.getElementById('result-sep'),
  resultTime: document.getElementById('result-time'),
  resultLoading: document.getElementById('result-loading'),
  loadingText: document.getElementById('loading-text'),
  statusText: document.getElementById('status-text'),
};

// ===== 状态 =====
// 置顶状态：默认 true，从 localStorage 恢复用户偏好
let pinnedOnTop = (localStorage.getItem('pinnedOnTop') ?? 'true') === 'true';
let lastSubmittedText = '';
let resultVisible = false;
let settings = null;
let selectedModelId = 'deepseek-default';
let editingModelId = 'deepseek-default';

// ===== 初始化 =====
async function init() {
  setStatus('就绪');
  hideResultArea();
  await loadSettings();

  // 绑定事件
  el.input.addEventListener('input', onInput);
  el.input.addEventListener('keydown', onKeydown);
  el.translateBtn.addEventListener('click', () => doTranslate());
  el.copyBtn.addEventListener('click', copyResult);
  el.clearBtn.addEventListener('click', clearAll);
  el.pinToggle.addEventListener('click', togglePin);
  el.settingsBtn.addEventListener('click', openSettings);
  el.modelSelect.addEventListener('change', onModelChange);
  el.settingsClose.addEventListener('click', closeSettings);
  el.settingsModal.addEventListener('click', onSettingsBackdropClick);
  el.settingsAdd.addEventListener('click', addModelConfig);
  el.settingsDelete.addEventListener('click', deleteEditingModel);
  el.settingsForm.addEventListener('submit', saveSettingsFromForm);
  setupWindowDrag();

  // 初始置顶状态
  await applyPinState(pinnedOnTop, /*silent=*/true);

  // 监听全局快捷键事件
  await setupShortcutListeners();

  // 自动聚焦输入框
  setTimeout(() => el.input.focus(), 100);
}

// ===== 设置与模型选择 =====
function defaultSettings() {
  return {
    selected_model_id: 'deepseek-default',
    models: [defaultModel()],
  };
}

function defaultModel() {
  return {
    id: 'deepseek-default',
    name: 'DeepSeek Cloud',
    base_url: 'https://api.deepseek.com/v1',
    api_key: '',
    model: 'deepseek-v4-flash',
  };
}

function currentModel() {
  return settings?.models.find(model => model.id === selectedModelId)
    ?? settings?.models[0]
    ?? defaultModel();
}

function currentModelName() {
  return currentModel().name || '当前模型';
}

async function loadSettings() {
  try {
    settings = invoke ? await invoke('get_settings') : defaultSettings();
  } catch (e) {
    console.warn('设置加载失败:', e);
    settings = defaultSettings();
  }

  selectedModelId = settings.selected_model_id || 'deepseek-default';
  editingModelId = selectedModelId;
  renderModelSelect();
  renderSettingsModelList();
  renderSettingsForm();
  updateCurrentModelLabel();
}

function renderModelSelect() {
  el.modelSelect.innerHTML = '';
  for (const model of settings.models) {
    const option = document.createElement('option');
    option.value = model.id;
    option.textContent = model.name;
    el.modelSelect.appendChild(option);
  }
  el.modelSelect.value = selectedModelId;
}

async function onModelChange() {
  selectedModelId = el.modelSelect.value;
  settings.selected_model_id = selectedModelId;
  editingModelId = selectedModelId;
  updateCurrentModelLabel();
  renderSettingsModelList();
  renderSettingsForm();
  await persistSettings();
}

function updateCurrentModelLabel() {
  el.currentModelLabel.textContent = currentModelName();
}

async function persistSettings() {
  if (!invoke) return;
  try {
    settings = await invoke('save_settings', { settings });
    selectedModelId = settings.selected_model_id;
    renderModelSelect();
    updateCurrentModelLabel();
  } catch (e) {
    console.warn('设置保存失败:', e);
    setStatus('设置保存失败');
  }
}

function openSettings() {
  el.settingsModal.hidden = false;
  setWindowExpanded(true);
  renderSettingsModelList();
  renderSettingsForm();
  el.settingsName.focus();
}

function closeSettings() {
  el.settingsModal.hidden = true;
  if (!resultVisible) setWindowExpanded(false);
}

function onSettingsBackdropClick(event) {
  if (event.target.hasAttribute('data-settings-close')) {
    closeSettings();
  }
}

function renderSettingsModelList() {
  el.settingsModelList.innerHTML = '';
  for (const model of settings.models) {
    const item = document.createElement('button');
    item.type = 'button';
    item.className = 'settings-model-item';
    if (model.id === editingModelId) item.classList.add('active');
    item.textContent = model.name;
    item.addEventListener('click', () => {
      editingModelId = model.id;
      renderSettingsModelList();
      renderSettingsForm();
    });
    el.settingsModelList.appendChild(item);
  }
}

function editingModel() {
  return settings.models.find(model => model.id === editingModelId) ?? settings.models[0];
}

function renderSettingsForm() {
  const model = editingModel();
  if (!model) return;

  el.settingsName.value = model.name;
  el.settingsBaseUrl.value = model.base_url;
  el.settingsApiKey.value = model.api_key || '';
  el.settingsModelName.value = model.model;
  el.settingsDelete.disabled = model.id === 'deepseek-default';
}

function addModelConfig() {
  const id = `model-${Date.now()}`;
  settings.models.push({
    id,
    name: '新模型',
    base_url: 'https://api.example.com/v1',
    api_key: '',
    model: '',
  });
  editingModelId = id;
  renderSettingsModelList();
  renderSettingsForm();
}

function deleteEditingModel() {
  if (editingModelId === 'deepseek-default') return;

  settings.models = settings.models.filter(model => model.id !== editingModelId);
  if (selectedModelId === editingModelId) {
    selectedModelId = 'deepseek-default';
    settings.selected_model_id = selectedModelId;
  }
  editingModelId = selectedModelId;
  renderModelSelect();
  renderSettingsModelList();
  renderSettingsForm();
  updateCurrentModelLabel();
}

async function saveSettingsFromForm(event) {
  event.preventDefault();
  const model = editingModel();
  if (!model) return;

  model.name = el.settingsName.value.trim() || '未命名模型';
  model.base_url = el.settingsBaseUrl.value.trim();
  model.api_key = el.settingsApiKey.value.trim();
  model.model = el.settingsModelName.value.trim();
  settings.selected_model_id = selectedModelId;

  await persistSettings();
  renderSettingsModelList();
  renderSettingsForm();
  setStatus('设置已保存');
}

// 托盘菜单会触发该事件打开设置
window.openSettings = openSettings;

// ===== 快捷键监听 =====
async function setupShortcutListeners() {
  if (!listen) return;

  try {
    await listen('open-settings', () => {
      openSettings();
    });

    await listen('translate-selection', (event) => {
      if (event.payload && event.payload.text) {
        el.input.value = event.payload.text;
        onInput();
        doTranslate();
      }
    });
  } catch (e) {
    console.warn('快捷键监听设置失败:', e);
  }
}

// ===== 窗口拖动 =====
function setupWindowDrag() {
  if (!invoke || !el.dialogHeader) return;

  el.dialogHeader.addEventListener('mousedown', (event) => {
    if (event.button !== 0 || isInteractiveTarget(event.target)) return;
    startWindowDrag();
  });
}

function isInteractiveTarget(target) {
  return Boolean(target.closest('button, textarea, input, select, a'));
}

async function startWindowDrag() {
  try {
    await invoke('start_window_drag');
  } catch (e) {
    console.warn('窗口拖动启动失败:', e);
  }
}

// ===== 输入处理 =====
function onInput() {
  const text = el.input.value;
  el.charCount.textContent = text.length;

  // 语言检测：判断中/英方向
  if (text.trim().length === 0) {
    lastSubmittedText = '';
    hideResultArea();
    el.langHint.textContent = '等待输入';
    el.sourceLang.textContent = '输入';
    el.targetLang.textContent = '译文';
    return;
  }

  if (resultVisible && text.trim() !== lastSubmittedText) {
    hideResultArea();
  }

  const hasChinese = /[一-鿿]/.test(text);
  const hasEnglish = /[a-zA-Z]{2,}/.test(text);

  if (hasChinese && !hasEnglish) {
    el.langHint.textContent = '中文 → 英文';
    el.sourceLang.textContent = '中文';
    el.targetLang.textContent = '英文';
  } else if (hasEnglish && !hasChinese) {
    el.langHint.textContent = '英文 → 中文';
    el.sourceLang.textContent = '英文';
    el.targetLang.textContent = '中文';
  } else if (hasChinese && hasEnglish) {
    el.langHint.textContent = '混合文本';
    el.sourceLang.textContent = '输入';
    el.targetLang.textContent = '译文';
  } else {
    el.langHint.textContent = '自动识别';
  }
}

function onKeydown(e) {
  // Enter: 翻译
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
    e.preventDefault();
    doTranslate();
  }
  // Escape: 清空
  else if (e.key === 'Escape') {
    e.preventDefault();
    clearAll();
  }
}

// ===== 翻译逻辑（仅云端） =====
async function doTranslate() {
  const text = el.input.value.trim();
  if (!text) {
    hideResultArea();
    return;
  }

  lastSubmittedText = text;
  showLoading();
  setStatus('翻译中…');

  const startTime = performance.now();

  try {
    let result;
    if (invoke) {
      result = await invoke('translate_cloud', { text, modelId: selectedModelId });
    } else {
      // 开发模式：模拟翻译
      result = await devTranslate(text);
    }

    if (text !== lastSubmittedText || el.input.value.trim() !== text) {
      return;
    }

    const elapsed = ((performance.now() - startTime) / 1000).toFixed(2);
    showResult(result, elapsed);
    setStatus('完成');
  } catch (err) {
    if (text !== lastSubmittedText || el.input.value.trim() !== text) {
      return;
    }

    showError(err);
    setStatus('翻译失败');
  }
}

// ===== 开发模式模拟 =====
async function devTranslate(text) {
  const hasChinese = /[一-鿿]/.test(text);
  await new Promise(r => setTimeout(r, 500));
  return {
    text: hasChinese
      ? `[DEV] English of: "${text}"`
      : `[DEV] 中译: "${text}"`,
    source: 'cloud',
    success: true,
    error: null,
  };
}

// ===== 置顶切换 =====
async function applyPinState(pinned, silent = false) {
  pinnedOnTop = pinned;
  if (pinned) {
    el.pinToggle.classList.add('pin-active');
    el.pinToggle.title = '已置顶，点击取消';
    el.pinToggle.setAttribute('aria-label', '取消钉住窗口');
  } else {
    el.pinToggle.classList.remove('pin-active');
    el.pinToggle.title = '点击钉住窗口';
    el.pinToggle.setAttribute('aria-label', '钉住窗口');
  }
  el.pinToggle.setAttribute('aria-pressed', String(pinned));
  localStorage.setItem('pinnedOnTop', String(pinned));

  if (invoke) {
    try {
      await invoke('set_always_on_top', { pinned });
      if (!silent) {
        setStatus(pinned ? '已置顶' : '已取消置顶');
      }
    } catch (e) {
      console.warn('置顶切换失败:', e);
      if (!silent) setStatus('置顶切换失败');
    }
  }
}

function togglePin() {
  applyPinState(!pinnedOnTop);
}

// ===== UI 状态 =====
function showResultArea() {
  if (el.resultArea) {
    el.resultArea.hidden = false;
  }
  resultVisible = true;
  setWindowExpanded(true);
}

function hideResultArea() {
  const wasResultVisible = resultVisible;

  if (el.resultArea) {
    el.resultArea.hidden = true;
  }
  el.resultPlaceholder.style.display = 'none';
  el.resultContent.style.display = 'none';
  el.resultLoading.style.display = 'none';
  el.resultText.textContent = '';
  el.resultSep.style.display = 'none';
  el.resultSource.textContent = '';
  el.resultTime.textContent = '';
  el.copyBtn.disabled = true;
  resultVisible = false;
  if (wasResultVisible) {
    setWindowExpanded(false);
  }
}

async function setWindowExpanded(expanded) {
  if (!invoke) return;

  try {
    await invoke('set_window_expanded', { expanded });
  } catch (e) {
    console.warn('窗口尺寸切换失败:', e);
  }
}

function showLoading() {
  showResultArea();
  el.resultPlaceholder.style.display = 'none';
  el.resultContent.style.display = 'none';
  el.resultLoading.style.display = 'flex';
  el.loadingText.textContent = `${currentModelName()} 正在翻译…`;
  el.translateBtn.disabled = true;
  el.copyBtn.disabled = true;
}

function showResult(result, elapsed) {
  showResultArea();
  el.resultLoading.style.display = 'none';
  el.resultPlaceholder.style.display = 'none';
  el.resultContent.style.display = 'block';

  // 重新触发现代淡入动画
  el.resultText.style.animation = 'none';
  el.resultText.offsetHeight; // reflow
  el.resultText.style.animation = '';

  el.resultText.textContent = result.text;
  el.resultSource.textContent = result.source || currentModelName();
  el.resultSource.className = 'result-source cloud';
  el.resultSep.style.display = 'inline';
  el.resultTime.textContent = `${elapsed}s`;

  el.translateBtn.disabled = false;
  el.copyBtn.disabled = false;
}

function showError(err) {
  showResultArea();
  el.resultLoading.style.display = 'none';
  el.resultPlaceholder.style.display = 'none';
  el.resultContent.style.display = 'block';

  el.resultText.textContent = `翻译失败：${err}`;
  el.resultSource.textContent = '错误';
  el.resultSource.className = 'result-source cloud';
  el.resultSep.style.display = 'none';
  el.resultTime.textContent = '';

  el.translateBtn.disabled = false;
  el.copyBtn.disabled = true;
}

function setStatus(msg) {
  el.statusText.textContent = msg;
}

// ===== 复制/清空 =====
async function copyResult() {
  const text = el.resultText.textContent;
  if (!text) return;

  try {
    await navigator.clipboard.writeText(text);
    const original = el.copyBtn.textContent;
    el.copyBtn.textContent = '✓';
    setStatus('已复制译文');
    setTimeout(() => {
      el.copyBtn.textContent = original;
    }, 1200);
  } catch (e) {
    setStatus('复制失败');
  }
}

function clearAll() {
  el.input.value = '';
  lastSubmittedText = '';
  hideResultArea();
  el.langHint.textContent = '等待输入';
  el.sourceLang.textContent = '输入';
  el.targetLang.textContent = '译文';
  el.charCount.textContent = '0';
  el.copyBtn.disabled = true;
  el.input.focus();
  setStatus('就绪');
}

// ===== 启动 =====
document.addEventListener('DOMContentLoaded', init);
