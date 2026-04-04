from abc import ABC, abstractmethod
from pathlib import Path

class BaseConverter(ABC):
    @abstractmethod
    def convert(self, file_path: Path) -> str:
        """
        Convert the given file to Markdown string.
        """
        pass
