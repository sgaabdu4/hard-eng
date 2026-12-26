for (const field of document.querySelectorAll('.field input, .field select')) {
  field.value = DATA.values[field.name] ?? '';
  const error = DATA.errors[field.name];
  if (!error) continue;
  const text = document.createElement('p');
  text.className = 'error';
  text.id = `${field.id}-error`;
  text.textContent = error;
  field.setAttribute('aria-invalid', 'true');
  field.setAttribute('aria-describedby', text.id);
  field.after(text);
}
