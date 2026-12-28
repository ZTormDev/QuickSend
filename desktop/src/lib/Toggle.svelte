<script>
  let { checked = false, disabled = false, label, onchange } = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {disabled}
  onclick={() => onchange?.(!checked)}
  class="relative h-[22px] w-[38px] shrink-0 rounded-full transition-colors duration-150 disabled:opacity-40
    {checked ? 'bg-accent' : 'bg-line'}"
>
  <span
    class="absolute top-[3px] h-4 w-4 rounded-full transition-[left] duration-150
      {checked ? 'left-[19px] bg-on-accent' : 'left-[3px] bg-white'}"
  ></span>
</button>
