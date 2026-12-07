<script lang="ts">
  import type { SelectOption } from "../lib/types";

  interface Props {
    studentName: string;
    semesters: SelectOption[];
    currentSemester: string;
    syncing: boolean;
    onSelectSemester: (sem: string) => void;
    onSync: () => void;
    onLogout: () => void;
  }

  let {
    studentName,
    semesters,
    currentSemester,
    syncing,
    onSelectSemester,
    onSync,
    onLogout
  }: Props = $props();
</script>

<header class="sticky top-0 z-30 border-b border-[#e4e4e7] bg-white">
  <div class="mx-auto flex max-w-7xl items-center justify-between gap-4 px-4 sm:px-6 h-14">
    <div class="flex items-center gap-6">
      <div class="flex items-center gap-2.5">
        <span class="text-base font-semibold tracking-[-0.02em] text-[#18181b]">at-sim</span>
        {#if semesters.length > 0}
          <select
            aria-label="Semester"
            value={currentSemester}
            disabled={syncing}
            onchange={(e) => onSelectSemester((e.currentTarget as HTMLSelectElement).value)}
            class="rounded-md border border-[#e4e4e7] bg-[#f8f8f7] px-2 py-1 text-xs font-medium text-[#52525b] focus:border-[#2563eb] focus:outline-none"
          >
            {#each semesters as sem (sem.value)}
              <option value={sem.value}>{sem.label}</option>
            {/each}
          </select>
        {/if}
      </div>

      <nav aria-label="Primary" class="flex items-center">
        <button
          type="button"
          class="relative flex h-14 items-center px-1 text-sm font-medium text-[#18181b]"
        >
          Attendance
          <span class="absolute inset-x-0 bottom-0 h-0.5 bg-[#2563eb]"></span>
        </button>
      </nav>
    </div>

    <div class="flex items-center gap-2.5 sm:gap-3">
      <button
        type="button"
        onclick={onSync}
        disabled={syncing}
        title="Sync latest data from Etlab"
        class="inline-flex items-center gap-1.5 rounded-lg border border-[#e4e4e7] bg-white px-2.5 py-1.5 text-xs font-medium text-[#18181b] transition-colors duration-150 hover:bg-[#f1f1ee] disabled:opacity-50"
      >
        <svg
          class="h-3.5 w-3.5 {syncing ? 'animate-spin' : ''}"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
          <path d="M3 3v5h5" />
          <path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" />
          <path d="M16 16h5v5" />
        </svg>
        <span class="hidden sm:inline">{syncing ? "Syncing…" : "Sync"}</span>
      </button>

      <div class="hidden sm:flex items-center border-l border-[#e4e4e7] pl-3 text-right">
        <span class="text-xs font-medium text-[#18181b] tracking-wide">{studentName}</span>
      </div>

      <button
        type="button"
        onclick={onLogout}
        class="rounded-lg border border-transparent px-2.5 py-1.5 text-xs font-medium text-[#52525b] transition-colors duration-150 hover:bg-[#f1f1ee] hover:text-[#18181b]"
      >
        Sign out
      </button>
    </div>
  </div>
  <div class="sm:hidden border-t border-[#e4e4e7] bg-[#f8f8f7] px-4 py-1.5 flex items-center justify-between">
    <span class="text-xs font-medium text-[#52525b]">{studentName}</span>
  </div>
</header>
