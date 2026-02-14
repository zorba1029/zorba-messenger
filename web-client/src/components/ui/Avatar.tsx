import { avatarColorFromId, initialsFromName } from '../../lib/colors';

interface AvatarProps {
  userId?: string;
  name?: string;
  size?: 'sm' | 'md' | 'lg';
  online?: boolean;
}

const sizes = {
  sm: 'w-8 h-8 text-xs',
  md: 'w-10 h-10 text-sm',
  lg: 'w-16 h-16 text-xl',
} as const;

const dotSizes = {
  sm: 'w-2.5 h-2.5 border',
  md: 'w-3 h-3 border-2',
  lg: 'w-4 h-4 border-2',
} as const;

export default function Avatar({ userId, name, size = 'md', online }: AvatarProps) {
  const bgColor = avatarColorFromId(userId || '');
  const initials = initialsFromName(name || '');

  return (
    <div className="relative inline-flex shrink-0">
      <div
        className={`${sizes[size]} rounded-full flex items-center justify-center font-semibold text-white select-none`}
        style={{ backgroundColor: bgColor }}
      >
        {initials}
      </div>
      {online !== undefined && (
        <span
          className={`absolute bottom-0 right-0 ${dotSizes[size]} rounded-full border-white dark:border-sidebar ${
            online ? 'bg-[#4DCD5E]' : 'bg-gray-400'
          }`}
        />
      )}
    </div>
  );
}
