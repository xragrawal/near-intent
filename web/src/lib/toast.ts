export type ToastType = 'info' | 'success' | 'error';

export function showToast(message: string, type: ToastType = 'info') {
  if (typeof document === 'undefined') return;
  const div = document.createElement('div');
  div.style.position = 'fixed';
  div.style.top = '20px';
  div.style.right = '20px';
  div.style.padding = '10px 14px';
  div.style.borderRadius = '8px';
  div.style.fontSize = '12px';
  div.style.fontWeight = '600';
  div.style.color = '#fff';
  div.style.zIndex = '9999';
  div.style.background = type === 'success' ? '#22c55e' : type === 'error' ? '#ef4444' : '#3b82f6';
  div.textContent = message;
  document.body.appendChild(div);
  setTimeout(() => div.remove(), 3000);
}



