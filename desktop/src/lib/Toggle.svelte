<script>
  let { checked = false, disabled = false, onchange } = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  {disabled}
  onclick={() => onchange?.(!checked)}
  class="relative h-6 w-11 shrink-0 rounded-full transition-colors duration-200 disabled:opacity-40
    {checked ? 'accent-gradient' : 'bg-[var(--track)] border border-[var(--stroke)]'}"
>
  <span
    class="absolute top-1/2 h-[18px] w-[18px] -translate-y-1/2 rounded-full bg-white shadow-md transition-all duration-200
      {checked ? 'left-[22px]' : 'left-[3px]'}"
  ></span>
</button>
