import { Search, Menu } from 'lucide-react';

interface SidebarHeaderProps {
  onMenuClick: () => void;
  searchQuery: string;
  onSearchChange: (query: string) => void;
}

export default function SidebarHeader({ onMenuClick, searchQuery, onSearchChange }: SidebarHeaderProps) {
  return (
    <div className="h-14 flex items-center px-3 gap-2 border-b border-gray-200 dark:border-white/10 bg-white dark:bg-dark-bg shrink-0">
      <button
        onClick={onMenuClick}
        className="p-1.5 rounded-full hover:bg-gray-100 dark:hover:bg-white/10 text-gray-600 dark:text-gray-300 transition-colors shrink-0"
      >
        <Menu size={20} />
      </button>

      <div className="flex-1 flex items-center bg-gray-100 dark:bg-white/10 rounded-full px-3 py-1.5 gap-2">
        <Search size={16} className="text-gray-400 shrink-0" />
        <input
          type="text"
          value={searchQuery}
          onChange={e => onSearchChange(e.target.value)}
          placeholder="Search"
          className="flex-1 bg-transparent text-sm text-gray-900 dark:text-white outline-none placeholder:text-gray-400 dark:placeholder:text-gray-500"
        />
      </div>
    </div>
  );
}
