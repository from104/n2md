from pathlib import Path
import pandas as pd
from .base import BaseConverter

class ExcelConverter(BaseConverter):
    def convert(self, file_path: Path) -> str:
        """
        Convert Excel/CSV to Markdown using pandas.
        Converts all sheets in an Excel file.
        """
        extension = file_path.suffix.lower()
        markdown_output = []

        try:
            if extension == '.csv':
                df = pd.read_csv(file_path)
                markdown_output.append(df.to_markdown(index=False))
            
            elif extension in ['.xlsx', '.xls']:
                # Read all sheets
                dfs = pd.read_excel(file_path, sheet_name=None)
                
                for sheet_name, df in dfs.items():
                    markdown_output.append(f"## Sheet: {sheet_name}\n")
                    markdown_output.append(df.to_markdown(index=False))
                    markdown_output.append("\n\n")
            
            else:
                return f"[Error: Unsupported Excel format {extension}]"
                
        except Exception as e:
            return f"[Error converting Excel: {e}]"

        return "".join(markdown_output)
